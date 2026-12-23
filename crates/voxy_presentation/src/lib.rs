//! Turns gameplay state into draw-ready geometry for every host.
//!
//! The editor, the native player and the browser player show the same scenes,
//! so what a decal, a particle, a text label, a UI image or a fog volume looks
//! like is decided here once. The images they use are loaded and cached here too,
//! for hosts that read them from project files. Decals also stay on the GPU here,
//! see [`DecalPass`]; the other geometry is uploaded by the hosts. Hosts keep what
//! really differs between them: where a key points to, the order of passes and
//! how a failure is reported. The shadow rules serve the two players; the editor
//! has its own shadow component and applies its own rules to it.

mod decals;
mod hud;
mod images;
mod light;
mod particles;
mod scene_cache;
mod text;
mod textures;
mod ui_images;

pub use decals::{
    DecalPass, DecalQuad, decal_batches, decal_texture_keys, scene_decal_quads, sort_decals,
};
pub use hud::{Cached, HudImages, HudText};
pub use images::{
    charge_image_bytes, image_mip_chain_bytes, overlay_image_limits, overlay_image_sampling,
};
pub use light::{FogScene, active_shadow, casts_shadow, has_lit_receiver};
pub use particles::{
    particle_batches, particle_preload_keys, particle_sprite_quads, particle_texture_keys,
    particle_trail_quads,
};
pub use scene_cache::{Provenance, SceneCache};
pub use text::{TextLayer, label_glyph_draws, label_layers};
pub use textures::{CachedTexture, SourceState, TextureCache};
pub use ui_images::{ui_image_batches, ui_image_mesh, ui_image_texture_keys};

/// Geometry that draws with one texture. `None` selects the host's white
/// fallback, and so does a key the host could not load.
#[derive(Debug)]
pub struct TexturedMesh {
    /// Logical asset key.
    pub texture: Option<String>,
    /// Triangles of this draw.
    pub mesh: voxy_render::SceneMesh,
}

/// Failures while building draw-ready geometry.
#[derive(Debug, thiserror::Error)]
pub enum PresentationError {
    /// A live decal is outside the bounds its codec accepts.
    #[error("invalid game.decal-3d.v1 descriptor")]
    InvalidDecal,
    /// A UI image is outside the bounds its codec accepts.
    #[error("invalid game.ui-image.v1 descriptor")]
    InvalidUiImage,
    /// One draw needs more vertices than an index can address.
    #[error("overlay vertex budget exceeded")]
    VertexBudget,
    /// Decoded textures need more memory than one scene may use.
    #[error("decal texture byte budget exceeded")]
    ImageByteBudget,
    /// A scene refers to more images of one kind than allowed.
    #[error("{0} texture count budget exceeded")]
    TextureCount(&'static str),
    /// Images of one kind need more memory than allowed.
    #[error("{0} texture byte budget exceeded")]
    TextureBytes(&'static str),
    /// The scene graph rejected a node lookup.
    #[error(transparent)]
    SceneGraph(#[from] voxy_scene::SceneGraphError),
    /// The renderer rejected the geometry.
    #[error(transparent)]
    Scene(#[from] voxy_render::SceneError),
    /// The sprite batch rejected a quad.
    #[error(transparent)]
    SpriteBatch(#[from] voxy_render::SpriteBatchError),
}
