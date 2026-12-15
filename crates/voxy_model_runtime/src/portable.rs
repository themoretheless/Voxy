//! Portable slots bind to the packaged revision. Historical editor snapshots
//! keep their separate allocation archive and may retain pre-reload sources.
use super::*;

type Revisions = BTreeMap<AssetId, Arc<ModelAsset>>;
type Clip = (Arc<AnimationClip>, Option<Arc<PropertyClip>>);

fn clip_key(
    models: &Revisions,
    clip: &Arc<AnimationClip>,
    property: Option<&Arc<PropertyClip>>,
) -> Option<String> {
    let (id, model, index) = models.iter().find_map(|(id, model)| {
        model
            .animations
            .iter()
            .position(|c| Arc::ptr_eq(c, clip))
            .map(|index| (id, model, index))
    })?;
    if let Some(track) = property
        && (!model.has_morph() || model.property_clip(index).ok()? != track.as_ref())
    {
        return None;
    }
    // Event and receipt records can refer to the same skeletal clip without
    // the morph track. Keep those bindings distinct, even for duplicate names.
    Some(format!("{index}:{}:{}", u8::from(property.is_some()), id.0))
}

fn resolve_clip(models: &Revisions, key: &str) -> Option<Clip> {
    let mut parts = key.splitn(3, ':');
    let index = parts.next()?.parse::<usize>().ok()?;
    let has_property = parts.next()?;
    let id = parts.next()?;
    let model = models.get(&AssetId(id.to_owned()))?;
    let clip = model.animations.get(index)?.clone();
    let property = match has_property {
        "0" => None,
        "1" if model.has_morph() => Some(Arc::new(model.property_clip(index).ok()?.clone())),
        _ => return None,
    };
    if clip_key(models, &clip, property.as_ref())?.as_str() != key {
        return None;
    }
    Some((clip, property))
}

impl AnimationRuntime {
    /// Encode only retained model owners. Graph clocks already live in scene data.
    pub fn capture_portable(
        &self,
        scene: &SceneGraph,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        models: &Revisions,
        limit: usize,
    ) -> Result<Option<String>, PlaybackError> {
        if self.owners.is_empty() {
            return Ok(None);
        }
        self.checkpoint(
            scene,
            identify,
            |model| {
                models
                    .iter()
                    .find_map(|(id, other)| Arc::ptr_eq(model, other).then(|| id.0.clone()))
            },
            |clip, property| clip_key(models, clip, property),
            limit,
        )?
        .to_json(limit)
        .map(Some)
    }

    /// Stage complete playback before installing the host scene. A legacy
    /// slot has no 3D clock and starts the first clip on its next fixed tick.
    pub fn restore_portable(
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        models: &Revisions,
        text: Option<&str>,
        limit: usize,
    ) -> Result<Self, PlaybackError> {
        let Some(text) = text else {
            return Ok(Self::default());
        };
        let saved = AnimationRuntimeCheckpoint::from_json(text, limit)?;
        if saved.owners.is_empty() || saved.owners.len() > MAX_OWNERS {
            return Err("invalid portable animation owner count".into());
        }
        for entry in &saved.owners {
            let node = resolve(&entry.id).ok_or("missing portable animation owner")?;
            entry.validate_binding(scene, node, models, limit)?;
        }
        let runtime = saved.prepare(
            scene,
            resolve,
            |key| models.get(&AssetId(key.into())).cloned(),
            |key| resolve_clip(models, key),
            limit,
        )?;
        for owner in runtime.owners.values() {
            owner.validate_portable_clips(limit)?;
        }
        Ok(runtime)
    }
}

impl SavedOwner {
    fn validate_binding(
        &self,
        scene: &SceneGraph,
        node: NodeId,
        models: &Revisions,
        limit: usize,
    ) -> Result<(), PlaybackError> {
        let target = scene
            .component::<ModelInstance>(node)?
            .ok_or("missing portable model instance")?;
        let profile = scene.component::<crate::ModelRetarget>(node)?;
        let source = profile.map_or(&target.asset.0, |p| &p.source);
        if self.model != target.asset.0
            || &self.animation_model != source
            || self.profile.as_ref() != profile
            || scene
                .component::<crate::ModelAnimationGraph>(node)?
                .is_some()
            || scene
                .component::<ModelPart>(node)?
                .is_some_and(|p| p.node != u32::MAX)
        {
            return Err("portable animation differs from its scene binding".into());
        }
        let model = models.get(&target.asset).ok_or("unknown target revision")?;
        let animation = models
            .get(&AssetId(source.clone()))
            .ok_or("unknown source revision")?;
        if let Some(profile) = profile {
            let binding = profile
                .compile_models(animation, model)?
                .checkpoint(limit)
                .map_err(|e| e.to_string())?;
            if serde_json::to_string(&Some(binding))? != serde_json::to_string(&self.binding)? {
                return Err("portable binding differs from the compiled retarget profile".into());
            }
        }
        if self.settings.resolve_clip(animation)? != self.settings.clip {
            return Err("portable animation clip does not match its selection".into());
        }
        Ok(())
    }
}

impl Owner {
    fn validate_portable_clips(&self, limit: usize) -> Result<(), PlaybackError> {
        let selected = self
            .settings
            .clip
            .and_then(|i| self.animation_model.animations.get(i));
        match (self.playback.pose_blend_phases(), selected) {
            (None, None) => (),
            (Some(phases), Some(clip)) if std::ptr::eq(phases.target.clip, clip.as_ref()) => (),
            _ => return Err("portable animation target clip changed".into()),
        }
        // The source, frozen intervals, event tracks and motion receipts can
        // refer to more clips than the current target. Check them all.
        self.playback.checkpoint(
            |clip, property| {
                let index = self
                    .animation_model
                    .animations
                    .iter()
                    .position(|c| Arc::ptr_eq(c, clip))?;
                if let Some(track) = property
                    && self.animation_model.property_clip(index).ok()? != track.as_ref()
                {
                    return None;
                }
                Some(format!("{index}:{}", u8::from(property.is_some())))
            },
            limit,
        )?;
        Ok(())
    }
}
