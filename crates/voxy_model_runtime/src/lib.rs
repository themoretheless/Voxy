//! Shared fixed-step model playback for editor Play and native games.
//! One owner advances the clip, submits motion, and publishes an accepted pose.

pub mod animation_runtime;
pub mod animation_sources;
pub mod foot_placement;
pub mod locomotion;
pub mod model_playback;
pub use animation_runtime::AnimationRuntime;
pub use foot_placement::{FootBinding, ModelFootPlacement};
pub use locomotion::ModelLocomotion;
pub use voxy_model::{ModelAnimation, ModelAnimationGraph, ModelRetarget};
#[cfg(test)]
use voxy_model::{ModelAnimationEvent, RetargetJointProfile};

/// Failures while resolving a model, staging motion or restoring playback.
#[derive(Debug, thiserror::Error)]
pub enum PlaybackError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    SceneGraph(#[from] voxy_scene::SceneGraphError),
    #[error(transparent)]
    Model(#[from] voxy_model::ModelError),
    #[error(transparent)]
    Gameplay(#[from] voxy_gameplay::GameplayError),
    #[error(transparent)]
    Physics(#[from] voxy_gameplay::PhysicsError),
    #[error(transparent)]
    Animation(#[from] voxy_animation::AnimationError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    IntRange(#[from] std::num::TryFromIntError),
}

#[cfg(test)]
impl PartialEq for PlaybackError {
    fn eq(&self, other: &Self) -> bool {
        self.to_string() == other.to_string()
    }
}

impl From<String> for PlaybackError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}
impl From<&str> for PlaybackError {
    fn from(message: &str) -> Self {
        Self::Message(message.into())
    }
}

/// A scene instance references a logical resource independently of its geometry revision.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelInstance {
    #[serde(with = "model_instance_asset_id")]
    pub asset: voxy_assets::AssetId,
}
mod model_instance_asset_id {
    pub fn serialize<S: serde::Serializer>(
        id: &voxy_assets::AssetId,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&id.0)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<voxy_assets::AssetId, D::Error> {
        <String as serde::Deserialize>::deserialize(deserializer).map(voxy_assets::AssetId)
    }
}
/// Index of an imported hierarchy node in a shared model resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPart {
    pub node: u32,
}

/// Compare immutable model bindings while allowing playback and graph state to advance.
pub fn same_binding(
    source: &voxy_scene::SceneGraph,
    from: voxy_scene::NodeId,
    restored: &voxy_scene::SceneGraph,
    to: voxy_scene::NodeId,
) -> Result<bool, PlaybackError> {
    Ok(
        source.component::<ModelPart>(from)? == restored.component::<ModelPart>(to)?
            && source.component::<ModelRetarget>(from)?
                == restored.component::<ModelRetarget>(to)?
            && source.component::<ModelLocomotion>(from)?
                == restored.component::<ModelLocomotion>(to)?
            && source.component::<ModelFootPlacement>(from)?
                == restored.component::<ModelFootPlacement>(to)?,
    )
}
