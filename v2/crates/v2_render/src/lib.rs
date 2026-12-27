//! Unified Forward+ PBR RenderGraph for 3D meshes, voxel worlds, shadows, sky, tonemap, and UI.

mod chunks;
mod decals;
mod fog;
mod gpu;
mod lights;
mod mesh;
mod mesh_pass;
mod png;
mod renderer;
mod shaders;
mod simplify;
mod skin_pass;
mod sprites;
mod texture;

pub use gpu::GpuContext;
pub use mesh::{MeshPool, MeshVertex, builtin_mesh};
pub use png::{encode_png_rgba, write_png_rgba};
pub use renderer::{
    FrameStats, Outline, RenderCamera, RenderOptions, WorldRenderer, find_active_camera,
    read_texture_rgba,
};
pub use shaders::load_shader_source;
pub use texture::GpuTexture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_preprocessor_resolves_includes() {
        let src = load_shader_source("mesh_pbr.wgsl").unwrap();
        assert!(src.contains("struct FrameGlobals"));
        assert!(src.contains("fn eval_pbr"));
        assert!(src.contains("fn sample_env_radiance"));
        assert!(!src.contains("#include"));
    }

    #[test]
    fn png_encoder_writes_valid_signature_and_chunks() {
        let rgba = [
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let png = encode_png_rgba(2, 2, &rgba).unwrap();
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
    }
}
