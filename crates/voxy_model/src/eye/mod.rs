//! Deterministic hybrid procedural/photographic human eyes for Voxy.
//!
//! The generator produces an anatomical sclera with an anterior opening, a recessed
//! iris annulus, a dark pupil backing and a separate spherical corneal cap. Iris and
//! sclera color, tangent-space normal and occlusion/roughness/metallic textures are
//! generated on the CPU. Scleral vessels remain beneath a low-roughness tear film;
//! subtle tissue color and relief avoid a uniform white plastic globe. Recolored
//! CC0 photographic iris detail is enabled by default;
//! set [`IrisParams::photographic_detail`] to `0.0` for fully procedural pigment.
//! Positions use meters, the gaze axis is `+Z`, and `+Y` is up. [`EyeAnimator`]
//! produces deterministic saccades, fixation drift and light-driven pupil poses;
//! [`GeneratedEye::apply_pose`] applies them without rebuilding textures.
//! Geometry converts directly into [`voxy_render::SceneMesh`], and images convert into
//! [`voxy_render::ImageAsset`].
//!
//! ```no_run
//! use voxy_model::eye::{EyeConfig, IrisColor, IrisParams, generate};
//!
//! let mut config = EyeConfig::default();
//! config.seed = 42;
//! config.iris = IrisParams::preset(IrisColor::Blue);
//! let eye = generate(&config)?;
//! assert_eq!(eye.meshes.len(), 4);
//! let scene_meshes = eye.to_scene_meshes()?;
//! assert_eq!(scene_meshes.len(), 4);
//! # Ok::<(), voxy_model::eye::EyeError>(())
//! ```
//!
//! The textures and PBR values are inputs for a physically based renderer. Final
//! realism also depends on corneal transmission/refraction, soft lighting and the
//! surrounding eyelids and skin; this module deliberately does not impose a renderer.

mod animation;
mod config;
mod error;
mod generator;
mod mesh;
mod noise;
mod physiology;
mod scene;
mod texture;

pub use animation::{EyeAnimator, EyeControl, EyePose};
pub use config::{EyeAnatomy, EyeConfig, IrisColor, IrisParams, MeshQuality, ScleraParams};
pub use error::EyeError;
pub use generator::{GeneratedEye, generate};
pub use mesh::{AlphaMode, EyeMesh, EyePart, EyeVertex, PbrMaterial};
pub use physiology::{
    minimum_jerk_saccade_progress, pupil_diameter_mm, saccade_peak_angular_velocity_deg_s,
};
pub use scene::SceneEyeMesh;
pub use texture::{EyeTextures, Rgba8Image, TextureKind};
