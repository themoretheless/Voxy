//! Particle components the browser project runtime can load.
use voxy_gameplay::ParticleRenderer3D;

/// Registers the particle components owned by the browser project runtime:
/// emitter, optional renderer and external-force volume.
pub(crate) fn register_project_particles(
    registry: &mut voxy_scene::ComponentRegistry,
) -> Result<(), voxy_scene::DocumentError> {
    registry.register::<voxy_gameplay::ParticleEmitter3D>("game.particle-emitter-3d.v1")?;
    registry.register::<ParticleRenderer3D>("game.particle-renderer-3d.v1")?;
    // Mesh-renderer particles draw through the projected triangle batch instead
    // of billboards; the host still has to load and validate the component so
    // those particles never become wrong billboard quads.
    registry
        .register::<voxy_gameplay::ParticleMeshRenderer3D>("game.particle-mesh-renderer-3d.v1")?;
    registry.register::<voxy_gameplay::ParticleExternalForceElement>(
        "game.particle-external-force.v1",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_registry_registers_particle_renderer_codec() {
        let mut registry = voxy_scene::ComponentRegistry::default();
        register_project_particles(&mut registry).unwrap();
        let names: Vec<&str> = registry.schemas().collect();
        assert!(names.contains(&"game.particle-emitter-3d.v1"), "{names:?}");
        assert!(names.contains(&"game.particle-renderer-3d.v1"), "{names:?}");
        assert!(
            names.contains(&"game.particle-mesh-renderer-3d.v1"),
            "{names:?}"
        );
        assert!(
            names.contains(&"game.particle-external-force.v1"),
            "{names:?}"
        );
    }
}
