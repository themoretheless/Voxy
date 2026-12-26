//! Unity-style mesh-template particle rendering (first end-to-end slice).
//!
//! [`ParticleMeshRenderer3D`] is an optional `game.particle-mesh-renderer-3d.v1`
//! component on the same scene node as a [`ParticleEmitter3D`]. Its presence
//! turns that emitter's live particles into copies of a small, authored triangle
//! mesh instead of billboards:
//!
//! * the mesh template is authored in local template units in three fields:
//!   `vertices` (`3..=64` finite points with Euclidean norm `|v| <= 100`),
//!   `triangles` (`1..=128` index triples into `vertices`, each with a
//!   non-degenerate area greater than [`MIN_PARTICLE_MESH_TRIANGLE_AREA`]) and
//!   optional `uvs` (exactly one finite `[u, v]` per vertex). Unknown fields
//!   are rejected.
//!
//! Textured mesh particles sample the template `uvs` per vertex exactly as
//! authored (the per-particle transform, rotation and size never alter UVs)
//! when **both** the template has `uvs` and the owning emitter has a
//! [`ParticleEmitter3D::texture`] key. The key comes from
//! [`ParticleSystem::particle_texture`] and is exposed together with the UVs
//! by [`ParticleSystem::particle_mesh_texture`] /
//! [`ParticleSystem::particle_mesh_uvs`]. Hosts batch mesh particles by that
//! key after the shared sort (contiguous same-key runs in first-occurrence
//! order), keep `texture: None` for untextured particles and resolve a
//! missing or undecodable key through the same white fallback as billboards,
//! retaining the template UVs and tint. `texture_sheet` is billboard-only:
//! template UVs are final for mesh particles and no sprite-sheet frame is
//! applied.
//!
//! Without template `uvs`, or without an emitter `texture` key, a mesh
//! particle stays on the legacy untextured path: every corner keeps
//! `SceneVertex::uv = [0, 0]`, its batch has `texture: None` and an emitter
//! texture is ignored. That keeps the pre-texture mesh output bit-identical:
//! an emitter texture without template UVs is not sampled, and template UVs
//! without a texture key change nothing.
//! * a live particle's world-space vertices are
//!   `position + Rz(rotation) * (vertex * size)`: template units are scaled by
//!   the live [`Particle3D::size`] field (so one template unit is
//!   `particle.size` world units), rotated counter-clockwise around the world
//!   `+Z` axis by `Particle3D::rotation` radians (the same counter-clockwise
//!   sign convention as the billboard rotation) and translated to
//!   `Particle3D::position`. The `z` component is scaled like `x`/`y`; the
//!   particle velocity is not applied to the mesh orientation.
//! * the template is bound to its owning emitter only: [`ParticleSystem`]
//!   resolves it from the particle's owning emitter id, never from another
//!   emitter on the same node or scene. `sync` (and `build`) refresh it, so
//!   editing/removing the component changes the geometry of future renders
//!   while live particles and their parallel state (trails, custom data,
//!   triggers, lights) stay untouched.
//! * no billboard geometry is produced for a mesh-renderer emitter: the
//!   editor, native player and browser player all skip those particles in
//!   their billboard/quad paths and paint the same depth-sorted projected
//!   triangle batch instead. Each template triangle is projected corner by
//!   corner through [`project_particle_point`] (all-or-nothing clipping: any
//!   clipped/behind/non-finite corner drops the triangle, and screen area
//!   `<= 1e-4` px² is skipped), every corner takes the flat
//!   [`particle_render_color`] plus the template UVs for a textured particle
//!   (`uv = [0, 0]` on the legacy untextured path), and the mesh batches are
//!   appended last, after every trail and billboard batch.
//!
//! [`ParticleRenderer3D`] is optional for a mesh-renderer emitter. When one is
//! authored, its `sort_mode` / `sorting_fudge` still choose the painter order
//! of the mesh particles (the default `by_distance` sorts by the projected
//! particle centre's `ndc.z`); its billboard `render_mode` and size fields are
//! ignored because no billboard is produced.
//!
//! [`ParticleMeshRenderer3D`] requires a same-owner
//! `game.particle-emitter-3d.v1`; a mesh renderer on a node without an emitter
//! is rejected by metadata validation, [`ParticleSystem::build`] and
//! [`ParticleSystem::sync`]. Descriptors on inactive nodes are still validated
//! (and rejected when invalid), but only effectively active mesh renderers
//! count toward [`MAX_PARTICLE_MESH_RENDERERS`]. `ParticleRenderer3D` itself is
//! unchanged (it stays `Copy`); the mesh template lives in its own component so
//! legacy scene JSON without the new component remains byte-for-byte identical.

use std::collections::BTreeSet;

use super::*;

/// Smallest accepted number of template vertices.
pub const MIN_PARTICLE_MESH_VERTICES: usize = 3;
/// Largest accepted number of template vertices.
pub const MAX_PARTICLE_MESH_VERTICES: usize = 64;
/// Largest accepted number of template triangles.
pub const MAX_PARTICLE_MESH_TRIANGLES: usize = 128;
/// Largest accepted Euclidean length of a template vertex (`|v| <= 100`).
pub const MAX_PARTICLE_MESH_VERTEX_LENGTH: f32 = 100.0;
/// Smallest accepted triangle area (in squared template units) of a
/// non-degenerate template triangle; triangles at or below this area are
/// rejected by [`ParticleMeshRenderer3D::validate`].
pub const MIN_PARTICLE_MESH_TRIANGLE_AREA: f32 = 1.0e-6;
/// Maximum number of effectively active `game.particle-mesh-renderer-3d.v1`
/// components. Matches the 64-active-emitter cap; inactive nodes are ignored.
pub const MAX_PARTICLE_MESH_RENDERERS: usize = 64;

/// Builds the shared "invalid descriptor" error with a concrete reason.
fn invalid_mesh_descriptor(reason: &str) -> GameplayError {
    GameplayError::Message(format!(
        "invalid game.particle-mesh-renderer-3d.v1 descriptor: {reason}"
    ))
}

/// Authored `game.particle-mesh-renderer-3d.v1` mesh template for one emitter.
///
/// The component is deliberately not `Copy` (unlike [`ParticleRenderer3D`]):
/// it owns the validated template vectors. Use [`ParticleRenderer3D`] for the
/// billboard/render settings and this component for mesh-mode particles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleMeshRenderer3D {
    /// Local template vertices in template units (scaled by `particle.size` at
    /// render time): `3..=64` finite points with Euclidean norm `<= 100`.
    pub vertices: Vec<[f32; 3]>,
    /// Triangle index triples into [`Self::vertices`]: `1..=128` triples, each
    /// non-degenerate (area `> MIN_PARTICLE_MESH_TRIANGLE_AREA`).
    pub triangles: Vec<[u32; 3]>,
    /// Optional per-vertex UVs; when present its length must equal
    /// [`Self::vertices`] and every value must be finite. They are sampled
    /// per vertex for a mesh particle whose owning emitter also has a
    /// `texture` key; a `texture_sheet` does not apply to mesh UVs. Without
    /// `uvs` (or without an emitter texture) the legacy untextured
    /// `uv = [0, 0]` path is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uvs: Option<Vec<[f32; 2]>>,
}

impl ParticleMeshRenderer3D {
    /// Whether the template passes every structural validation rule.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.validate().is_ok()
    }

    /// Validates the template and reports a concrete, schema-prefixed reason.
    ///
    /// # Errors
    /// Rejects a vertex/triangle count outside the documented bounds, a
    /// non-finite or over-length vertex, an out-of-range triangle index, a
    /// degenerate triangle (area `<= MIN_PARTICLE_MESH_TRIANGLE_AREA`), a
    /// non-finite UV or a UV count that differs from the vertex count.
    pub fn validate(&self) -> Result<(), GameplayError> {
        let vertex_count = self.vertices.len();
        if !(MIN_PARTICLE_MESH_VERTICES..=MAX_PARTICLE_MESH_VERTICES).contains(&vertex_count) {
            return Err(invalid_mesh_descriptor(&format!(
                "vertices count {vertex_count} is outside {MIN_PARTICLE_MESH_VERTICES}..={MAX_PARTICLE_MESH_VERTICES}"
            )));
        }
        for (index, vertex) in self.vertices.iter().enumerate() {
            if vertex.iter().any(|value| !value.is_finite()) {
                return Err(invalid_mesh_descriptor(&format!(
                    "vertex {index} is not finite"
                )));
            }
            let length_squared: f32 = vertex.iter().map(|value| value * value).sum();
            if !length_squared.is_finite()
                || length_squared
                    > MAX_PARTICLE_MESH_VERTEX_LENGTH * MAX_PARTICLE_MESH_VERTEX_LENGTH
            {
                return Err(invalid_mesh_descriptor(&format!(
                    "vertex {index} exceeds |v| <= {MAX_PARTICLE_MESH_VERTEX_LENGTH}"
                )));
            }
        }
        if !(1..=MAX_PARTICLE_MESH_TRIANGLES).contains(&self.triangles.len()) {
            return Err(invalid_mesh_descriptor(&format!(
                "triangles count {} is outside 1..={MAX_PARTICLE_MESH_TRIANGLES}",
                self.triangles.len()
            )));
        }
        for (index, triangle) in self.triangles.iter().enumerate() {
            for &vertex in triangle {
                if vertex as usize >= vertex_count {
                    return Err(invalid_mesh_descriptor(&format!(
                        "triangle {index} references vertex {vertex}, but only {vertex_count} vertices exist"
                    )));
                }
            }
            let [a, b, c] = triangle.map(|vertex| Vec3::from_array(self.vertices[vertex as usize]));
            let area = (b - a).cross(c - a).length() * 0.5;
            if !area.is_finite() || area <= MIN_PARTICLE_MESH_TRIANGLE_AREA {
                return Err(invalid_mesh_descriptor(&format!(
                    "triangle {index} is degenerate (area {area} <= {MIN_PARTICLE_MESH_TRIANGLE_AREA})"
                )));
            }
        }
        if let Some(uvs) = &self.uvs {
            if uvs.len() != vertex_count {
                return Err(invalid_mesh_descriptor(&format!(
                    "uvs count {} does not match vertices count {vertex_count}",
                    uvs.len()
                )));
            }
            for (index, uv) in uvs.iter().enumerate() {
                if uv.iter().any(|value| !value.is_finite()) {
                    return Err(invalid_mesh_descriptor(&format!(
                        "uvs[{index}] is not finite"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Extracts the validated runtime mesh template.
    ///
    /// # Errors
    /// Rejects the same malformed templates as [`Self::validate`].
    pub fn to_mesh(&self) -> Result<ParticleMesh3D, GameplayError> {
        self.validate()?;
        Ok(ParticleMesh3D {
            vertices: self.vertices.clone(),
            triangles: self.triangles.clone(),
            uvs: self.uvs.clone(),
        })
    }
}

/// Validated, runtime-owned mesh template for live mesh-renderer particles.
///
/// Extracted from [`ParticleMeshRenderer3D`] on `build`/`sync` and stored per
/// emitter in the [`ParticleSystem`]. Template units are world units multiplied
/// by [`Particle3D::size`]; see [`Self::transformed_vertices`].
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleMesh3D {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    uvs: Option<Vec<[f32; 2]>>,
}

impl ParticleMesh3D {
    /// Extracts a validated template from its authored component.
    ///
    /// # Errors
    /// Rejects the same malformed templates as
    /// [`ParticleMeshRenderer3D::validate`].
    pub fn from_renderer(renderer: &ParticleMeshRenderer3D) -> Result<Self, GameplayError> {
        renderer.to_mesh()
    }

    /// Template vertices in local template units.
    #[must_use]
    pub fn vertices(&self) -> &[[f32; 3]] {
        &self.vertices
    }

    /// Template triangle index triples (winding is preserved by projection).
    #[must_use]
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Optional per-vertex UVs, parallel to [`Self::vertices`] when present.
    /// Sampled only for textured mesh particles; see
    /// [`ParticleSystem::particle_mesh_uvs`].
    #[must_use]
    pub fn uvs(&self) -> Option<&[[f32; 2]]> {
        self.uvs.as_deref()
    }

    /// World-space vertices of this template instantiated for `particle`.
    ///
    /// Each template vertex `v` becomes
    /// `position + Rz(rotation) * (v * size)`, where `rotation` is in radians
    /// and turns counter-clockwise around world `+Z` (the billboard rotation
    /// sign convention). Template units are thus multiplied by the live
    /// `Particle3D::size` field: one template unit is `particle.size` world
    /// units. The first slice uses the live `size` field directly; the
    /// billboard-only lifetime `size -> end_size` interpolation and
    /// `min_particle_size` / `max_particle_size` clamps do not apply.
    #[must_use]
    pub fn transformed_vertices(&self, particle: &Particle3D) -> Vec<[f32; 3]> {
        let (sin, cos) = particle.rotation.sin_cos();
        let scale = particle.size;
        self.vertices
            .iter()
            .map(|vertex| {
                let x = vertex[0] * scale;
                let y = vertex[1] * scale;
                [
                    particle.position[0] + x * cos - y * sin,
                    particle.position[1] + x * sin + y * cos,
                    particle.position[2] + vertex[2] * scale,
                ]
            })
            .collect()
    }
}

/// Validates every `game.particle-mesh-renderer-3d.v1` descriptor in `scene`
/// (including inactive nodes), the same-owner emitter requirement and the
/// active mesh-renderer budget.
///
/// This is the scene metadata hook for `validate_common_game_descriptors` and
/// the same check [`ParticleSystem::build`] and [`ParticleSystem::sync`] run.
/// Inactive nodes still have their descriptor and owner validated, but they
/// are ignored by the budget and by the live system.
///
/// # Errors
/// Rejects invalid mesh templates (with a concrete reason), mesh renderers
/// whose owner has no `game.particle-emitter-3d.v1`, and more than
/// [`MAX_PARTICLE_MESH_RENDERERS`] effectively active mesh renderers.
pub fn validate_particle_mesh_renderers(scene: &SceneGraph) -> Result<(), GameplayError> {
    let mut active = 0_usize;
    for (owner, renderer) in scene.components::<ParticleMeshRenderer3D>() {
        renderer.validate()?;
        if scene.component::<ParticleEmitter3D>(owner)?.is_none() {
            return Err(
                "game.particle-mesh-renderer-3d.v1 requires a same-owner game.particle-emitter-3d.v1"
                    .into(),
            );
        }
        if scene.active_in_hierarchy(owner)? {
            active += 1;
            if active > MAX_PARTICLE_MESH_RENDERERS {
                return Err("particle mesh renderer capacity".into());
            }
        }
    }
    Ok(())
}

/// Reads and validates the same-owner mesh template for an active emitter
/// owner (`None` when no `game.particle-mesh-renderer-3d.v1` is authored).
pub(super) fn mesh_template_for(
    scene: &SceneGraph,
    owner: NodeId,
) -> Result<Option<ParticleMesh3D>, GameplayError> {
    scene
        .component::<ParticleMeshRenderer3D>(owner)?
        .map(ParticleMeshRenderer3D::to_mesh)
        .transpose()
}

impl ParticleSystem {
    /// Mesh template authored on the emitter owned by `owner`.
    ///
    /// Returns `None` for unknown owners and for emitters without a same-owner
    /// `game.particle-mesh-renderer-3d.v1`. A retired emitter keeps its last
    /// template while any of its live particles still reference it, matching
    /// [`ParticleSystem::particle_renderer`]. The template belongs to that
    /// emitter only; use [`Self::particle_mesh_for_particle`] to resolve the
    /// template of a specific live particle.
    #[must_use]
    pub fn particle_mesh_template(&self, owner: NodeId) -> Option<&ParticleMesh3D> {
        self.emitters
            .iter()
            .find(|state| state.owner == owner)
            .and_then(|state| state.mesh.as_ref())
    }

    /// Mesh template and live particle for the particle at `index`.
    ///
    /// `None` when `index` is out of range or the particle's owning emitter
    /// has no `game.particle-mesh-renderer-3d.v1`. The template is resolved
    /// from the particle's owning emitter id, so it is always the template of
    /// that emitter (never another emitter's template).
    #[must_use]
    pub fn particle_mesh_for_particle(
        &self,
        index: usize,
    ) -> Option<(&ParticleMesh3D, &Particle3D)> {
        let particle = self.particles.get(index)?;
        let emitter_id = *self.particle_emitters.get(index)?;
        let emitter = self.emitters.iter().find(|state| state.id == emitter_id)?;
        emitter.mesh.as_ref().map(|mesh| (mesh, particle))
    }

    /// Whether the live particle at `index` is rendered through a mesh
    /// template (its owning emitter has `game.particle-mesh-renderer-3d.v1`).
    /// Hosts use this to skip the particle in their billboard/quad paths; the
    /// triangle itself comes from [`Self::particle_mesh_for_particle`].
    #[must_use]
    pub fn particle_is_mesh(&self, index: usize) -> bool {
        self.particle_mesh_for_particle(index).is_some()
    }

    /// World-space vertices of the mesh template instantiated for the live
    /// particle at `index` (see [`ParticleMesh3D::transformed_vertices`]).
    /// `None` when the index is out of range or the particle is not a mesh
    /// particle.
    #[must_use]
    pub fn particle_mesh_world_vertices(&self, index: usize) -> Option<Vec<[f32; 3]>> {
        self.particle_mesh_for_particle(index)
            .map(|(mesh, particle)| mesh.transformed_vertices(particle))
    }

    /// Whether the mesh particle at `index` takes the textured mesh path.
    ///
    /// Requires a mesh template with per-vertex `uvs` **and** a texture key
    /// ([`ParticleEmitter3D::texture`]) on the particle's owning emitter.
    /// `texture_sheet` frames never change mesh UVs: the template UVs are
    /// final. `false` when `index` is out of range, is not a mesh particle,
    /// its template has no `uvs`, or its emitter has no texture key; hosts
    /// then keep the legacy untextured `uv = [0, 0]` / `texture: None` output.
    #[must_use]
    pub fn particle_mesh_is_textured(&self, index: usize) -> bool {
        self.particle_mesh_uvs(index).is_some()
    }

    /// Logical texture key for a textured mesh particle, or `None` on the
    /// legacy untextured mesh path.
    ///
    /// `Some` only when the particle's owning emitter has a mesh template
    /// with `uvs` and that emitter has a texture key (validated non-empty).
    /// The template UVs are used as-is; a [`ParticleEmitter3D::texture_sheet`]
    /// applies to billboards only and is never sampled for mesh particles.
    /// Hosts batch by this key and resolve it through their particle texture
    /// cache, keeping the same white fallback (with the template UVs and
    /// tint) as textured billboards when the key is missing or undecodable.
    #[must_use]
    pub fn particle_mesh_texture(&self, index: usize) -> Option<&str> {
        self.particle_mesh_uvs(index)?;
        self.particle_texture(index)
    }

    /// Per-vertex template UVs for a textured mesh particle.
    ///
    /// Returns the template's `uvs` slice only when the particle is a mesh
    /// particle, its template has `uvs` and its owning emitter has a texture
    /// key (see [`Self::particle_mesh_texture`]); otherwise `None`, meaning
    /// hosts must write the legacy `uv = [0, 0]` into a `texture: None`
    /// batch. UVs are unaffected by the per-particle transform.
    #[must_use]
    pub fn particle_mesh_uvs(&self, index: usize) -> Option<&[[f32; 2]]> {
        let (mesh, _) = self.particle_mesh_for_particle(index)?;
        let uvs = mesh.uvs()?;
        self.particle_texture(index)?;
        Some(uvs)
    }

    /// Whether any live particle's emitter has a mesh template. Hosts use this
    /// as the cheap switch to the mesh path: the editor, native player and
    /// browser player append the projected triangle batch after every
    /// billboard/trail batch.
    #[must_use]
    pub fn has_mesh_particles(&self) -> bool {
        let mesh_emitters: BTreeSet<u32> = self
            .emitters
            .iter()
            .filter(|state| state.mesh.is_some())
            .map(|state| state.id)
            .collect();
        !mesh_emitters.is_empty()
            && self
                .particle_emitters
                .iter()
                .any(|emitter| mesh_emitters.contains(emitter))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_authoring_game_descriptors;
    use voxy_scene::Transform;

    fn emitter() -> ParticleEmitter3D {
        ParticleEmitter3D {
            lifetime: 1.0,
            gravity: 0.0,
            speed: 0.0,
            size: 1.0,
            initial_burst: 1,
            ..ParticleEmitter3D::default()
        }
    }

    fn template() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        }
    }

    fn template_b() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 2.0]],
            triangles: vec![[0, 1, 2]],
            uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        }
    }

    fn add_emitter(
        scene: &mut SceneGraph,
        translation: [f32; 3],
        emitter: ParticleEmitter3D,
    ) -> NodeId {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::from_array(translation),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        owner
    }

    fn live_particle() -> Particle3D {
        Particle3D {
            position: [10.0, 20.0, 30.0],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 2.0,
            end_size: 2.0,
            damping: 0.0,
            rotation: std::f32::consts::FRAC_PI_2,
            angular_velocity: 0.0,
        }
    }

    #[test]
    fn mesh_renderer_serde_roundtrips_and_rejects_unknown_fields() {
        let json = serde_json::json!({
            "vertices": [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 2.0]],
            "triangles": [[0, 1, 2]],
            "uvs": [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]
        });
        let parsed: ParticleMeshRenderer3D = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(parsed, template_b());
        assert_eq!(serde_json::to_value(&parsed).unwrap(), json);

        let without_uvs: ParticleMeshRenderer3D =
            serde_json::from_str(r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"triangles":[[0,1,2]]}"#)
                .unwrap();
        assert_eq!(without_uvs, template());
        let null_uvs: ParticleMeshRenderer3D = serde_json::from_str(
            r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"triangles":[[0,1,2]],"uvs":null}"#,
        )
        .unwrap();
        assert_eq!(null_uvs, template());
        let serialized = serde_json::to_value(&without_uvs).unwrap();
        assert!(serialized.get("uvs").is_none());
        assert_eq!(
            serialized,
            serde_json::json!({
                "vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                "triangles": [[0, 1, 2]]
            })
        );

        // Missing required fields are serde errors; unknown fields are denied.
        assert!(serde_json::from_str::<ParticleMeshRenderer3D>("{}").is_err());
        assert!(
            serde_json::from_str::<ParticleMeshRenderer3D>(
                r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]]}"#
            )
            .is_err()
        );
        let unknown = serde_json::from_str::<ParticleMeshRenderer3D>(
            r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"triangles":[[0,1,2]],"bogus":1}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(unknown.contains("unknown field"), "{unknown}");

        // Legacy components are untouched: the default renderer still
        // serializes to `{}` and the mesh template is a separate component.
        assert_eq!(
            serde_json::to_value(ParticleRenderer3D::default()).unwrap(),
            serde_json::json!({})
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table-style test enumerates every validation bound and rejection reason"
    )]
    fn mesh_renderer_validation_accepts_limits_and_rejects_bad_shapes() {
        assert!(template().valid());
        assert!(template_b().valid());

        // Inclusive bounds: 64 vertices, 128 triangles, |v| == 100 and an
        // optional UV list matching the vertex count.
        let mut max = template();
        max.vertices[1] = [100.0, 0.0, 0.0];
        max.vertices = vec![max.vertices[0], max.vertices[1], max.vertices[2]];
        max.vertices.resize(64, [0.0, 0.0, 0.0]);
        max.vertices[63] = [0.0, 0.0, 99.0];
        // The replicated zero vertices are unreferenced; every triangle below
        // references only the non-degenerate unit triangle.
        max.triangles = vec![[0, 1, 2]; 128];
        max.uvs = Some(vec![[0.0, 0.0]; 64]);
        assert!(max.valid(), "{:?}", max.validate());

        let mut too_many_vertices = max.clone();
        too_many_vertices.vertices.push([0.0, 0.0, 0.0]);
        too_many_vertices.uvs = Some(vec![[0.0, 0.0]; 65]);
        let error = too_many_vertices.validate().unwrap_err().to_string();
        assert!(error.starts_with("invalid game.particle-mesh-renderer-3d.v1 descriptor"));
        assert!(error.contains("vertices count 65"), "{error}");

        let mut too_few_vertices = template();
        too_few_vertices.vertices.truncate(2);
        too_few_vertices.triangles = vec![[0, 1, 0]];
        assert!(
            too_few_vertices
                .validate()
                .unwrap_err()
                .to_string()
                .contains("vertices count 2")
        );
        let mut too_many_triangles = max.clone();
        too_many_triangles.triangles.push([0, 1, 2]);
        assert!(
            too_many_triangles
                .validate()
                .unwrap_err()
                .to_string()
                .contains("triangles count 129")
        );
        let mut no_triangles = template();
        no_triangles.triangles.clear();
        assert!(
            no_triangles
                .validate()
                .unwrap_err()
                .to_string()
                .contains("triangles count 0")
        );

        for (vertex, label) in [
            ([100.01, 0.0, 0.0], "over-length x"),
            ([0.0, 0.0, -100.25], "over-length z"),
            ([60.0, 60.0, 60.0], "Euclidean norm over 100"),
            ([f32::NAN, 0.0, 0.0], "nan"),
            ([0.0, f32::INFINITY, 0.0], "infinite"),
        ] {
            let mut mesh = template();
            mesh.vertices[1] = vertex;
            let error = mesh.validate().unwrap_err().to_string();
            assert!(error.contains("vertex 1"), "{label}: {error}");
        }

        for triangle in [[0_u32, 1, 3], [3, 0, 1], [0, 4, 2]] {
            let mut mesh = template();
            mesh.triangles = vec![triangle];
            let error = mesh.validate().unwrap_err().to_string();
            assert!(error.contains("references vertex"), "{error}");
        }

        let collinear = ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        };
        assert!(
            collinear
                .validate()
                .unwrap_err()
                .to_string()
                .contains("degenerate")
        );
        let repeated = ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 0, 1]],
            uvs: None,
        };
        assert!(
            repeated
                .validate()
                .unwrap_err()
                .to_string()
                .contains("degenerate")
        );
        // Area exactly at the threshold is still degenerate (`area > epsilon`).
        let edge = ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [0.002, 0.0, 0.0], [0.0, 0.001, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        };
        assert!(edge.valid());
        let mut tiny = edge.clone();
        tiny.vertices[1] = [0.001, 0.0, 0.0];
        tiny.vertices[2] = [0.0, 0.001, 0.0];
        assert!(tiny.validate().is_err());
        // Degenerate in a 3D plane (collinear along Z) is rejected too.
        let mut z_line = template();
        z_line.vertices = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, 2.0]];
        assert!(
            z_line
                .validate()
                .unwrap_err()
                .to_string()
                .contains("degenerate")
        );

        let mut bad_uvs = template();
        bad_uvs.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0]]);
        assert!(
            bad_uvs
                .validate()
                .unwrap_err()
                .to_string()
                .contains("uvs count 2 does not match vertices count 3")
        );
        let mut nan_uvs = template();
        nan_uvs.uvs = Some(vec![[0.0, 0.0], [f32::NAN, 0.0], [0.0, 1.0]]);
        assert!(
            nan_uvs
                .validate()
                .unwrap_err()
                .to_string()
                .contains("uvs[1] is not finite")
        );

        let extracted = template().to_mesh().unwrap();
        assert_eq!(extracted.vertices(), template().vertices.as_slice());
        assert_eq!(extracted.triangles(), template().triangles.as_slice());
        assert_eq!(extracted.uvs(), None);
        assert_eq!(
            ParticleMesh3D::from_renderer(&template_b())
                .unwrap()
                .uvs()
                .unwrap()
                .len(),
            3
        );
        assert!(ParticleMesh3D::from_renderer(&collinear).is_err());
    }

    #[test]
    fn mesh_renderer_ownership_budget_and_inactive_validation() {
        // A mesh renderer on a node without a same-owner emitter is rejected by
        // metadata validation and by build.
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, template()).unwrap();
        let error = validate_authoring_game_descriptors(&scene, 64).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("same-owner game.particle-emitter-3d.v1"),
            "{error}"
        );
        assert!(ParticleSystem::build(&scene, 8).is_err());
        assert!(validate_particle_mesh_renderers(&scene).is_err());

        // A valid pair passes both metadata validation and build.
        let mut scene = SceneGraph::new(8);
        let owner = add_emitter(&mut scene, [0.0; 3], emitter());
        scene.insert_component(owner, template()).unwrap();
        assert!(validate_authoring_game_descriptors(&scene, 64).is_ok());
        assert!(validate_particle_mesh_renderers(&scene).is_ok());
        assert_eq!(ParticleSystem::build(&scene, 8).unwrap().len(), 1);

        // Invalid descriptors are still rejected on inactive owners.
        let mut scene = SceneGraph::new(8);
        let owner = add_emitter(&mut scene, [0.0; 3], emitter());
        let mut invalid = template();
        invalid.triangles = vec![[0, 1, 9]];
        scene.insert_component(owner, invalid).unwrap();
        scene.set_active(owner, false).unwrap();
        let error = validate_authoring_game_descriptors(&scene, 64).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("game.particle-mesh-renderer-3d.v1")
        );
        assert!(ParticleSystem::build(&scene, 8).is_err());

        // A valid mesh renderer on an inactive emitter is validated, ignored
        // by the budget and absent from the live system.
        let mut scene = SceneGraph::new(8);
        let owner = add_emitter(&mut scene, [0.0; 3], emitter());
        scene.insert_component(owner, template()).unwrap();
        scene.set_active(owner, false).unwrap();
        assert!(validate_authoring_game_descriptors(&scene, 64).is_ok());
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert_eq!(system.emitter_count(), 0);
        assert!(!system.has_mesh_particles());
        assert!(system.particle_mesh_template(owner).is_none());

        // The active mesh-renderer budget is 64; inactive renderers do not count.
        let mut scene = SceneGraph::new(80);
        let mut owners = Vec::new();
        for _ in 0..MAX_PARTICLE_MESH_RENDERERS {
            let owner = add_emitter(
                &mut scene,
                [0.0; 3],
                ParticleEmitter3D {
                    initial_burst: 0,
                    ..ParticleEmitter3D::default()
                },
            );
            scene.insert_component(owner, template()).unwrap();
            owners.push(owner);
        }
        assert!(validate_particle_mesh_renderers(&scene).is_ok());
        let extra = add_emitter(
            &mut scene,
            [0.0; 3],
            ParticleEmitter3D {
                initial_burst: 0,
                ..ParticleEmitter3D::default()
            },
        );
        scene.insert_component(extra, template()).unwrap();
        assert_eq!(
            validate_particle_mesh_renderers(&scene)
                .unwrap_err()
                .to_string(),
            "particle mesh renderer capacity"
        );
        assert!(validate_authoring_game_descriptors(&scene, 64).is_err());
        assert!(ParticleSystem::build(&scene, 8).is_err());
        scene.set_active(extra, false).unwrap();
        assert!(validate_particle_mesh_renderers(&scene).is_ok());
    }

    #[test]
    fn particle_system_maps_live_particles_to_their_own_emitter_template() {
        let mut scene = SceneGraph::new(8);
        let owner_a = add_emitter(&mut scene, [1.0, 0.0, 0.0], emitter());
        let owner_b = add_emitter(&mut scene, [2.0, 0.0, 0.0], emitter());
        let owner_c = add_emitter(&mut scene, [3.0, 0.0, 0.0], emitter());
        let owner_without_emitter = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner_a, template()).unwrap();
        scene.insert_component(owner_b, template_b()).unwrap();

        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.len(), 3);
        assert!(system.has_mesh_particles());
        let mesh_a = ParticleMesh3D::from_renderer(&template()).unwrap();
        let mesh_b = ParticleMesh3D::from_renderer(&template_b()).unwrap();
        assert_eq!(system.particle_mesh_template(owner_a), Some(&mesh_a));
        assert_eq!(system.particle_mesh_template(owner_b), Some(&mesh_b));
        assert!(system.particle_mesh_template(owner_c).is_none());
        assert!(
            system
                .particle_mesh_template(owner_without_emitter)
                .is_none()
        );

        let index_at = |x: f32| {
            system
                .particles()
                .iter()
                .position(|particle| (particle.position[0] - x).abs() < 1e-5)
                .unwrap()
        };
        let (a, b, c) = (index_at(1.0), index_at(2.0), index_at(3.0));
        let (resolved, particle) = system.particle_mesh_for_particle(a).unwrap();
        assert_eq!(resolved, &mesh_a);
        assert_eq!(particle.position, [1.0, 0.0, 0.0]);
        assert!(system.particle_is_mesh(a));
        let (resolved, _) = system.particle_mesh_for_particle(b).unwrap();
        assert_eq!(resolved, &mesh_b);
        assert_eq!(
            system.particle_mesh_for_particle(b).unwrap().0,
            &mesh_b,
            "template resolves from the particle's emitter id, not the first emitter"
        );
        assert!(system.particle_mesh_for_particle(c).is_none());
        assert!(!system.particle_is_mesh(c));
        assert!(system.particle_mesh_for_particle(3).is_none());
        assert_ne!(system.particle_mesh_template(owner_a).unwrap(), &mesh_b);
        assert_eq!(
            system.particle_mesh_world_vertices(a).unwrap(),
            mesh_a.transformed_vertices(&system.particles()[a])
        );
        assert!(system.particle_mesh_world_vertices(c).is_none());
        assert!(system.particle_mesh_world_vertices(3).is_none());

        // A mesh-free system reports no mesh particles/templates.
        let mut plain = SceneGraph::new(4);
        let plain_owner = add_emitter(&mut plain, [0.0; 3], emitter());
        let plain_system = ParticleSystem::build(&plain, 8).unwrap();
        assert!(!plain_system.has_mesh_particles());
        assert!(plain_system.particle_mesh_for_particle(0).is_none());
        assert!(plain_system.particle_mesh_template(plain_owner).is_none());
        assert!(plain_system.particle_mesh_world_vertices(0).is_none());
    }

    #[test]
    fn textured_mesh_queries_require_template_uvs_and_emitter_texture() {
        let uvs = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let mut scene = SceneGraph::new(8);

        // Template uvs + emitter texture: the textured mesh path.
        let mut textured = emitter();
        textured.texture = Some("fx/mesh".into());
        let textured_owner = add_emitter(&mut scene, [0.0; 3], textured);
        let mut with_uvs = template();
        with_uvs.uvs = Some(uvs.clone());
        scene
            .insert_component(textured_owner, with_uvs.clone())
            .unwrap();

        // Template uvs without an emitter texture: legacy untextured path.
        let plain_owner = add_emitter(&mut scene, [1.0, 0.0, 0.0], emitter());
        scene
            .insert_component(plain_owner, with_uvs.clone())
            .unwrap();

        // Emitter texture without template uvs: the texture is ignored and
        // the particle stays on the legacy untextured path.
        let mut texture_only = emitter();
        texture_only.texture = Some("fx/ignored".into());
        let no_uv_owner = add_emitter(&mut scene, [2.0, 0.0, 0.0], texture_only);
        scene.insert_component(no_uv_owner, template()).unwrap();

        // A textured billboard emitter without a mesh component is no mesh
        // particle at all.
        let mut billboard = emitter();
        billboard.texture = Some("fx/billboard".into());
        add_emitter(&mut scene, [3.0, 0.0, 0.0], billboard);

        let system = ParticleSystem::build(&scene, 16).unwrap();
        let index_at = |x: f32| {
            system
                .particles()
                .iter()
                .position(|particle| (particle.position[0] - x).abs() < 1e-5)
                .unwrap()
        };

        let textured_index = index_at(0.0);
        assert!(system.particle_mesh_is_textured(textured_index));
        assert_eq!(
            system.particle_mesh_texture(textured_index),
            Some("fx/mesh")
        );
        assert_eq!(
            system.particle_mesh_uvs(textured_index),
            Some(uvs.as_slice())
        );

        let plain_index = index_at(1.0);
        assert!(system.particle_is_mesh(plain_index));
        assert!(!system.particle_mesh_is_textured(plain_index));
        assert_eq!(system.particle_mesh_texture(plain_index), None);
        assert_eq!(system.particle_mesh_uvs(plain_index), None);

        let no_uv_index = index_at(2.0);
        assert!(system.particle_is_mesh(no_uv_index));
        assert!(!system.particle_mesh_is_textured(no_uv_index));
        assert_eq!(system.particle_mesh_texture(no_uv_index), None);
        assert_eq!(system.particle_mesh_uvs(no_uv_index), None);

        let billboard_index = index_at(3.0);
        assert!(!system.particle_is_mesh(billboard_index));
        assert!(!system.particle_mesh_is_textured(billboard_index));
        assert_eq!(system.particle_mesh_texture(billboard_index), None);
        assert_eq!(system.particle_mesh_uvs(billboard_index), None);
        assert_eq!(system.particle_mesh_texture(99), None);
        assert_eq!(system.particle_mesh_uvs(99), None);

        // The mesh texture key is already part of the preload key set (the
        // emitter texture is shared with billboard texturing).
        let keys = system.particle_texture_keys();
        assert!(keys.contains("fx/mesh"), "{keys:?}");
        assert!(keys.contains("fx/ignored"), "{keys:?}");
        assert!(keys.contains("fx/billboard"), "{keys:?}");
    }

    #[test]
    fn textured_mesh_uvs_ignore_texture_sheet_and_follow_sync() {
        let uvs = vec![[0.25, 0.25], [0.75, 0.25], [0.25, 0.75]];
        let mut sheet_emitter = emitter();
        sheet_emitter.texture = Some("fx/sheet".into());
        sheet_emitter.texture_sheet =
            Some(serde_json::from_str(r#"{"tiles_x":2,"tiles_y":2,"frame_count":4}"#).unwrap());
        let mut scene = SceneGraph::new(4);
        let owner = add_emitter(&mut scene, [0.0; 3], sheet_emitter.clone());
        let mut authored = template();
        authored.uvs = Some(uvs.clone());
        scene.insert_component(owner, authored.clone()).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();

        // The billboard sprite sheet selects a tile, but mesh UVs stay the
        // authored template UVs: template UVs take precedence.
        let sheet_rect = system.sprite_frame(0).unwrap();
        assert_ne!(sheet_rect, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(system.particle_mesh_texture(0), Some("fx/sheet"));
        assert_eq!(system.particle_mesh_uvs(0), Some(uvs.as_slice()));
        let template_rect = [uvs[0][0], uvs[0][1], uvs[1][0], uvs[1][1]];
        assert_ne!(sheet_rect, template_rect);

        // Removing the emitter texture on sync returns to the legacy
        // untextured mesh path (template UVs stay carried but unsampled).
        let mut untextured_emitter = sheet_emitter.clone();
        untextured_emitter.texture = None;
        untextured_emitter.texture_sheet = None;
        scene.insert_component(owner, untextured_emitter).unwrap();
        system.sync(&scene).unwrap();
        assert!(!system.particle_mesh_is_textured(0));
        assert_eq!(system.particle_mesh_texture(0), None);
        assert_eq!(system.particle_mesh_uvs(0), None);
        assert!(
            system
                .particle_mesh_for_particle(0)
                .unwrap()
                .0
                .uvs()
                .is_some()
        );

        // Restoring the texture but removing template uvs also stays legacy:
        // a texture without template UVs is not sampled for mesh particles.
        scene.insert_component(owner, sheet_emitter).unwrap();
        scene.insert_component(owner, template()).unwrap();
        system.sync(&scene).unwrap();
        assert!(
            system
                .particle_mesh_for_particle(0)
                .unwrap()
                .0
                .uvs()
                .is_none()
        );
        assert!(!system.particle_mesh_is_textured(0));
        assert_eq!(system.particle_mesh_texture(0), None);
        assert_eq!(system.particle_mesh_uvs(0), None);

        // Adding the uvs back on sync restores the textured path.
        scene.insert_component(owner, authored).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.particle_mesh_texture(0), Some("fx/sheet"));
        assert_eq!(system.particle_mesh_uvs(0), Some(uvs.as_slice()));
    }

    #[test]
    fn mesh_template_transforms_apply_z_rotation_size_and_translation() {
        let mesh = ParticleMesh3D::from_renderer(&ParticleMeshRenderer3D {
            vertices: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 3.0],
            ],
            triangles: vec![[0, 1, 2], [0, 1, 3]],
            uvs: None,
        })
        .unwrap();
        let particle = live_particle();
        let transformed = mesh.transformed_vertices(&particle);

        // Template units are world units multiplied by particle.size (2.0):
        // (1, 0) becomes (2, 0); +90° about +Z turns it into (0, 2), and
        // (0, 1) turns into (-2, 0). Translation is added afterwards.
        let expected = [
            [10.0, 20.0, 30.0],
            [10.0, 22.0, 30.0],
            [8.0, 20.0, 30.0],
            [10.0, 20.0, 36.0],
        ];
        for (actual, expected) in transformed.iter().zip(expected) {
            for channel in 0..3 {
                assert!(
                    (actual[channel] - expected[channel]).abs() < 1.0e-4,
                    "actual {actual:?} expected {expected:?}"
                );
            }
        }

        // Zero rotation and unit size keep the template vertices in place
        // around the particle position (with the same translation).
        let identity = Particle3D {
            position: [1.0, 2.0, 3.0],
            rotation: 0.0,
            size: 1.0,
            ..particle
        };
        assert_eq!(
            mesh.transformed_vertices(&identity),
            vec![
                [1.0, 2.0, 3.0],
                [2.0, 2.0, 3.0],
                [1.0, 3.0, 3.0],
                [1.0, 2.0, 6.0],
            ]
        );

        // Negative rotation turns the other way and size scales all axes.
        let negative = Particle3D {
            position: [0.0; 3],
            rotation: -std::f32::consts::FRAC_PI_2,
            size: 0.5,
            ..particle
        };
        let rotated = mesh.transformed_vertices(&negative);
        assert!((rotated[1][0] - 0.0).abs() < 1.0e-5);
        assert!((rotated[1][1] + 0.5).abs() < 1.0e-5);
        assert!((rotated[2][0] - 0.5).abs() < 1.0e-5);
        assert!((rotated[3][2] - 1.5).abs() < 1.0e-5);
    }

    #[test]
    fn mesh_template_changes_through_sync_and_survives_retirement() {
        let mut scene = SceneGraph::new(8);
        let owner = add_emitter(&mut scene, [0.0; 3], emitter());
        scene.insert_component(owner, template()).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let mesh_a = ParticleMesh3D::from_renderer(&template()).unwrap();
        let mesh_b = ParticleMesh3D::from_renderer(&template_b()).unwrap();
        assert_eq!(system.particle_mesh_for_particle(0).unwrap().0, &mesh_a);

        // Replacing the authored template only affects renders after `sync`.
        scene.insert_component(owner, template_b()).unwrap();
        assert_eq!(system.particle_mesh_for_particle(0).unwrap().0, &mesh_a);
        system.sync(&scene).unwrap();
        assert_eq!(system.particle_mesh_for_particle(0).unwrap().0, &mesh_b);
        assert_eq!(system.particle_mesh_template(owner), Some(&mesh_b));
        assert_eq!(
            system.particle_mesh_world_vertices(0).unwrap(),
            mesh_b.transformed_vertices(&system.particles()[0])
        );

        // Removing the component on sync returns the particle to the legacy
        // path (no mesh template, no billboard skip).
        scene
            .remove_component::<ParticleMeshRenderer3D>(owner)
            .unwrap();
        system.sync(&scene).unwrap();
        assert!(system.particle_mesh_for_particle(0).is_none());
        assert!(!system.has_mesh_particles());
        assert!(!system.particle_is_mesh(0));

        // Adding it back on sync picks up the template for existing particles.
        scene.insert_component(owner, template()).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.particle_mesh_for_particle(0).unwrap().0, &mesh_a);

        // Deactivating the emitter keeps live particles and their template
        // (like the renderer mapping), while a fresh build ignores the inactive
        // emitter entirely.
        scene.set_active(owner, false).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.len(), 1);
        assert_eq!(system.particle_mesh_for_particle(0).unwrap().0, &mesh_a);
        assert_eq!(system.particle_mesh_template(owner), Some(&mesh_a));
        assert!(system.has_mesh_particles());
        let fresh = ParticleSystem::build(&scene, 8).unwrap();
        assert!(fresh.is_empty());
        assert!(fresh.particle_mesh_template(owner).is_none());
        assert!(!fresh.has_mesh_particles());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one parity test covers custom data, trails, emit/burst/spawn and clear"
    )]
    fn mesh_renderer_preserves_parallel_state_and_emission_paths() {
        fn configured_emitter() -> ParticleEmitter3D {
            let mut emitter = emitter();
            emitter.initial_burst = 2;
            emitter.modules = vec![ParticleModule3D::CustomData {
                vector0: [1.0, 2.0, 3.0, 4.0],
                vector1: [5.0, 6.0, 7.0, 8.0],
                vector2: [9.0, 10.0, 11.0, 12.0],
                vector3: [13.0, 14.0, 15.0, 16.0],
            }];
            emitter.trail = Some(
                serde_json::from_str(r#"{"enabled":true}"#).expect("trail defaults deserialize"),
            );
            emitter
        }
        fn build_scene(with_mesh: bool) -> (SceneGraph, NodeId, ParticleSystem) {
            let mut scene = SceneGraph::new(8);
            let owner = add_emitter(&mut scene, [0.0; 3], configured_emitter());
            if with_mesh {
                scene.insert_component(owner, template()).unwrap();
            }
            let system = ParticleSystem::build(&scene, 8).unwrap();
            (scene, owner, system)
        }

        let (scene, owner, mut with_mesh) = build_scene(true);
        let (without_scene, _, mut without_mesh) = build_scene(false);
        assert_eq!(with_mesh.len(), 2);
        assert!(with_mesh.has_mesh_particles());
        assert_eq!(with_mesh.particles(), without_mesh.particles());
        assert_eq!(with_mesh.custom_data(), without_mesh.custom_data());
        assert!(with_mesh.particle_custom_data(0).is_some());
        assert_eq!(with_mesh.trail_strips(), without_mesh.trail_strips());
        assert_eq!(with_mesh.trail_strips().len(), 2);

        with_mesh.step(&scene, 0.1).unwrap();
        without_mesh.step(&without_scene, 0.1).unwrap();
        assert_eq!(with_mesh.particles(), without_mesh.particles());
        assert_eq!(with_mesh.custom_data(), without_mesh.custom_data());
        assert_eq!(with_mesh.trail_strips(), without_mesh.trail_strips());
        assert_eq!(
            with_mesh
                .particle_mesh_for_particle(0)
                .unwrap()
                .0
                .vertices(),
            template().vertices.as_slice()
        );

        // `emit`, `burst` and `spawn` still append particles; every particle of
        // the emitter resolves the template by owning emitter id.
        let before = with_mesh.len();
        let emitted = with_mesh
            .emit(
                owner,
                &ParticleEmitParams3D {
                    count: 1,
                    ..ParticleEmitParams3D::default()
                },
            )
            .unwrap();
        assert_eq!(emitted, 1);
        assert_eq!(with_mesh.len(), before + 1);
        let emitted_index = with_mesh.len() - 1;
        let (mesh, particle) = with_mesh.particle_mesh_for_particle(emitted_index).unwrap();
        assert_eq!(mesh, &ParticleMesh3D::from_renderer(&template()).unwrap());
        assert_eq!(particle.position, [0.0, 0.0, 0.0]);
        assert!(with_mesh.particle_custom_data(emitted_index).is_some());

        let burst = with_mesh.burst(&scene, owner, 2).unwrap();
        assert_eq!(burst, 2);
        let last = with_mesh.len() - 1;
        assert!(with_mesh.particle_mesh_for_particle(last).is_some());

        // A behavior-spawned emitter without a mesh component has no template
        // until one is authored and `sync`ed.
        let mut spawned_scene = SceneGraph::new(8);
        let before_spawn = with_mesh.len();
        let spawned_owner = with_mesh
            .spawn(&mut spawned_scene, None, Transform::default(), emitter())
            .unwrap();
        assert_eq!(with_mesh.len(), before_spawn + 1);
        let spawned_index = with_mesh.len() - 1;
        assert!(
            with_mesh
                .particle_mesh_for_particle(spawned_index)
                .is_none()
        );
        assert!(with_mesh.particle_mesh_template(spawned_owner).is_none());
        with_mesh.sync(&spawned_scene).unwrap();
        assert!(
            with_mesh
                .particle_mesh_for_particle(spawned_index)
                .is_none()
        );
        spawned_scene
            .insert_component(spawned_owner, template())
            .unwrap();
        with_mesh.sync(&spawned_scene).unwrap();
        assert!(with_mesh.particle_mesh_template(spawned_owner).is_some());
        assert!(
            with_mesh
                .particle_mesh_for_particle(spawned_index)
                .is_some()
        );
        // Retired emitters from the first scene keep their template for the
        // live particles they still own.
        assert!(with_mesh.particle_mesh_template(owner).is_some());
        assert!(with_mesh.particle_mesh_for_particle(0).is_some());
        for index in 0..with_mesh.len() {
            let _ = with_mesh.particle_mesh_for_particle(index);
        }

        // `clear` drops the particles; no mesh particle remains.
        with_mesh.clear();
        assert!(with_mesh.is_empty());
        assert!(!with_mesh.has_mesh_particles());
    }

    #[test]
    fn mesh_renderer_sync_rejects_invalid_or_unowned_templates() {
        let mut scene = SceneGraph::new(8);
        let owner = add_emitter(&mut scene, [0.0; 3], emitter());
        scene.insert_component(owner, template()).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();

        // An invalid descriptor on an inactive owner is validated by `sync`.
        let inactive = add_emitter(&mut scene, [0.0; 3], emitter());
        scene.set_active(inactive, false).unwrap();
        let mut invalid = template();
        invalid.triangles = vec![[0, 1, 7]];
        scene.insert_component(inactive, invalid).unwrap();
        let error = system.sync(&scene).unwrap_err().to_string();
        assert!(
            error.contains("game.particle-mesh-renderer-3d.v1"),
            "{error}"
        );
        scene
            .remove_component::<ParticleMeshRenderer3D>(inactive)
            .unwrap();
        system.sync(&scene).unwrap();

        // A mesh renderer on a node without an emitter is rejected by `sync`.
        let stray = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(stray, template()).unwrap();
        let error = system.sync(&scene).unwrap_err().to_string();
        assert!(
            error.contains("same-owner game.particle-emitter-3d.v1"),
            "{error}"
        );
        // The failed sync leaves the live system usable (no partial mutation).
        let live = system.particle_mesh_for_particle(0).is_some();
        assert!(live, "failed sync must not drop the live mesh template");
    }
}
