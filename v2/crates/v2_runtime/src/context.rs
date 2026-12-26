use v2_audio::register_audio_types;
use v2_ecs::{TypeRegistry, register_core_types};
use v2_physics::register_physics_types;
use v2_render::{GpuContext, MeshPool};

/// Long-lived resources shared between Edit and Play runtimes so Play starts in milliseconds.
#[derive(Debug)]
pub struct EngineContext {
    pub gpu: GpuContext,
    pub types: TypeRegistry,
    pub meshes: MeshPool,
}

impl EngineContext {
    pub fn new_headless() -> Result<Self, String> {
        let gpu = GpuContext::new_headless()?;
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        register_physics_types(&mut types);
        register_audio_types(&mut types);
        let meshes = MeshPool::with_builtins(&gpu);
        Ok(Self { gpu, types, meshes })
    }

    pub fn with_gpu(gpu: GpuContext) -> Self {
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        register_physics_types(&mut types);
        register_audio_types(&mut types);
        let meshes = MeshPool::with_builtins(&gpu);
        Self { gpu, types, meshes }
    }
}
