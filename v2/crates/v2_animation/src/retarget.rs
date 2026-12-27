//! Clips of one skeleton on another, joint by joint as a `*.retarget.json` file tells.

use crate::{Pose, Skeleton, Trs};
use std::collections::HashSet;
use v2_ecs::{JsonValue, parse_json};
use v2_math::{Quat, Vec3};

const MAX_SCALE: f32 = 1e6;

#[derive(Clone, Debug, PartialEq)]
pub struct JointPair {
    pub source: String,
    pub target: String,
    /// From the axes of the source joint to those of the target.
    pub rotation_basis: Quat,
    /// The same for the space of their parents, in which they move.
    pub translation_basis: Quat,
    pub translation_scale: f32,
}

/// What the file says, before it is known which models it is for.
#[derive(Clone, Debug, PartialEq)]
pub struct RetargetMap {
    pub joints: Vec<JointPair>,
}

fn pair(from: &JsonValue) -> Result<JointPair, String> {
    let known = [
        "source",
        "target",
        "rotation_basis",
        "translation_basis",
        "translation_scale",
    ];
    let fields = from.as_object().ok_or("an object is expected")?;
    if let Some(key) = fields.keys().find(|key| !known.contains(&&key[..])) {
        return Err(format!("unknown field `{key}`"));
    }
    let name = |key: &str| {
        let name = fields.get(key).and_then(JsonValue::as_str);
        let name = name.filter(|name| !name.is_empty());
        name.ok_or_else(|| format!("`{key}` is missing"))
    };
    let turn = |key: &str| {
        let Some(from) = fields.get(key) else {
            return Ok(Quat::IDENTITY);
        };
        let list = from.as_array().unwrap_or_default().iter();
        let list: Vec<_> = list.filter_map(JsonValue::as_f64).collect();
        let [x, y, z, w] = list[..] else {
            return Err(format!("`{key}` needs four numbers"));
        };
        let turn = Quat::new(x as f32, y as f32, z as f32, w as f32);
        let is_unit = (turn.length() - 1.0).abs() < 1e-3;
        let turn = is_unit.then(|| turn.normalize());
        turn.ok_or_else(|| format!("`{key}` is no rotation"))
    };
    let scale = fields.get("translation_scale");
    let scale = scale.map_or(Some(1.0), JsonValue::as_f64).map(|s| s as f32);
    let scale = scale.filter(|s| (0.0..=MAX_SCALE).contains(s));
    Ok(JointPair {
        source: name("source")?.into(),
        target: name("target")?.into(),
        rotation_basis: turn("rotation_basis")?,
        translation_basis: turn("translation_basis")?,
        translation_scale: scale
            .ok_or_else(|| format!("`translation_scale` has to be from 0 to {MAX_SCALE}"))?,
    })
}

impl RetargetMap {
    pub fn parse(text: &str) -> Result<Self, String> {
        let root = parse_json(text).map_err(|e| e.to_string())?;
        let fields = root.as_object().filter(|f| f.len() == 1);
        let joints = fields.and_then(|f| f.get("joints")?.as_array());
        let joints = joints.ok_or("a list `joints` is expected and nothing else")?;
        if joints.is_empty() || joints.len() > crate::MAX_JOINTS {
            return Err(format!("1 to {} joints are expected", crate::MAX_JOINTS));
        }
        let mut seen = HashSet::new();
        let mut read = Vec::new();
        for (i, from) in joints.iter().enumerate() {
            let pair = pair(from).map_err(|e| format!("joint {i}: {e}"))?;
            for end in [(0, pair.source.clone()), (1, pair.target.clone())] {
                if !seen.insert(end.clone()) {
                    return Err(format!("joint {i}: `{}` is there twice", end.1));
                }
            }
            read.push(pair);
        }
        Ok(Self { joints: read })
    }

    /// Finds the joints in two models.
    pub fn bind(&self, source: &Skeleton, target: &Skeleton) -> Result<Retargeting, String> {
        let find = |pair: &JointPair| {
            let ends = (source.find(&pair.source)?, target.find(&pair.target)?);
            Ok::<_, String>((ends.0, ends.1, pair.clone()))
        };
        let pairs = self.joints.iter().map(find).collect::<Result<_, _>>()?;
        Ok(Retargeting { pairs })
    }
}

/// Pairs of a joint of the source and one of the target.
#[derive(Clone, Debug, PartialEq)]
pub struct Retargeting {
    pairs: Vec<(usize, usize, JointPair)>,
}

impl Retargeting {
    /// The target joint that a source joint moves.
    pub fn target_of(&self, source: usize) -> Option<(usize, &JointPair)> {
        let pair = self.pairs.iter().find(|p| p.0 == source);
        pair.map(|(_, target, pair)| (*target, pair))
    }

    /// The source joint that moves a target joint.
    pub fn source_of(&self, target: usize) -> Option<usize> {
        let pair = self.pairs.iter().find(|p| p.1 == target);
        pair.map(|p| p.0)
    }

    pub fn apply(&self, source: &Skeleton, pose: &[Trs], target: &Skeleton, out: &mut Pose) {
        out.clear();
        out.extend_from_slice(target.bind());
        for (from, to, pair) in &self.pairs {
            let (bind, now) = (&source.bind()[*from], &pose[*from]);
            let basis = pair.rotation_basis;
            let turn = bind.rotation.conjugate() * now.rotation;
            let moved = pair
                .translation_basis
                .rotate_vec3(now.translation - bind.translation);
            let grown = |now: f32, bind: f32| now / bind;
            let out = &mut out[*to];
            out.rotation = (out.rotation * basis * turn * basis.conjugate()).normalize();
            out.translation += moved * pair.translation_scale;
            out.scale = out.scale
                * Vec3::new(
                    grown(now.scale.x, bind.scale.x),
                    grown(now.scale.y, bind.scale.y),
                    grown(now.scale.z, bind.scale.z),
                );
        }
    }
}
