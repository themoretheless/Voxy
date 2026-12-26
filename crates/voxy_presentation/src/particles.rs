//! Screen-space particle geometry: billboards, trail ribbons and mesh
//! particles.
//!
//! Live particles are projected through the scene camera into logical pixels
//! with a top-left origin; finished meshes are in clip space. They form an overlay: particles are ordered among
//! themselves, but world geometry never hides them.
//!
//! Painter order is trails, then billboards, then mesh particles. Inside each
//! layer the emitter's `ParticleRenderer3D` chooses the order, far to near by
//! default. Neighbours that share a texture key merge into one draw.
use crate::{PresentationError, TexturedMesh};
use glam::{Mat4, Vec2};
use std::collections::BTreeSet;
use voxy_gameplay::{
    Particle3D, ParticleEmitter3D, ParticleRenderer3D, ParticleSortItem, ParticleSystem,
    ParticleTrailStrip3D, project_particle_point,
};
use voxy_render::{SceneMesh, SceneVertex, Sprite, SpriteBatch, UiQuad};
use voxy_scene::SceneGraph;

/// Smallest projected triangle area (logical px²) worth drawing.
const MIN_SCREEN_TRIANGLE_AREA: f32 = 1.0e-4;

/// The whole image: `[u_min, v_min, u_max, v_max]`.
const FULL_UV: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// Projects one particle to its screen quad and its depth, farther is larger.
/// `None` means it is behind the camera, outside the view or not finite.
fn billboard_for(
    particle: &Particle3D,
    renderer: ParticleRenderer3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(f32, UiQuad)> {
    let quad = voxy_gameplay::particle_render_quad(particle, renderer, view_projection, viewport)?;
    Some((
        quad.depth,
        UiQuad {
            rect: quad.rect,
            color: quad.color,
            rotation: quad.rotation,
        },
    ))
}

/// Every visible billboard with its live index and sort key, not sorted yet.
/// Mesh particles have no billboard and are skipped.
fn visible_billboards(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> impl Iterator<Item = (usize, ParticleSortItem, UiQuad)> + '_ {
    system
        .particles()
        .iter()
        .enumerate()
        .filter(|(index, _)| !system.particle_is_mesh(*index))
        .filter_map(move |(index, particle)| {
            let renderer = system.particle_renderer(index).unwrap_or_default();
            let (depth, quad) = billboard_for(particle, renderer, view_projection, viewport)?;
            let sort = ParticleSortItem::new(index, depth, particle.age, renderer);
            Some((index, sort, quad))
        })
}

/// Untextured billboards of the live system in painter order.
#[must_use]
pub fn particle_sprite_quads(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<UiQuad> {
    let mut keyed: Vec<_> = visible_billboards(system, view_projection, viewport)
        .map(|(_, sort, quad)| (sort, quad))
        .collect();
    voxy_gameplay::sort_particles(&mut keyed, |(sort, _)| *sort);
    keyed.into_iter().map(|(_, quad)| quad).collect()
}

/// Untextured trail ribbons far to near: one tapered quad per pair of
/// neighbouring strip points.
#[must_use]
pub fn particle_trail_quads(
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<UiQuad> {
    let mut quads: Vec<_> = trails
        .iter()
        .flat_map(|trail| {
            voxy_gameplay::particle_trail_strip_quads(trail, None, view_projection, viewport)
        })
        .collect();
    quads.sort_by(|left, right| right.depth.total_cmp(&left.depth));
    quads
        .into_iter()
        .map(|quad| UiQuad {
            rect: quad.rect,
            color: quad.color,
            rotation: quad.rotation,
        })
        .collect()
}

fn push_sprite(
    batch: &mut SpriteBatch,
    quad: &UiQuad,
    uv: [f32; 4],
    viewport: Vec2,
) -> Result<(), PresentationError> {
    let [x, y, width, height] = quad.rect;
    let mut sprite = Sprite::from_logical_rect(
        Vec2::new(x, y),
        Vec2::new(width, height),
        viewport,
        quad.color,
    )?;
    sprite.rotation = quad.rotation;
    sprite.uv_min = Vec2::new(uv[0], uv[1]);
    sprite.uv_max = Vec2::new(uv[2], uv[3]);
    Ok(batch.push(sprite)?)
}

/// One untextured mesh: ribbons first, so they stay behind the particles.
fn untextured_mesh(
    sprites: &[UiQuad],
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<TexturedMesh>, PresentationError> {
    let ribbons = particle_trail_quads(trails, view_projection, viewport);
    if ribbons.is_empty() && sprites.is_empty() {
        return Ok(None);
    }
    let mut batch = SpriteBatch::new(ribbons.len() + sprites.len());
    for quad in ribbons.iter().chain(sprites) {
        push_sprite(&mut batch, quad, FULL_UV, viewport)?;
    }
    Ok(Some(TexturedMesh {
        texture: None,
        mesh: batch.mesh()?,
    }))
}

struct TexturedQuad {
    sort: ParticleSortItem,
    texture: Option<String>,
    uv: [f32; 4],
    quad: UiQuad,
}

/// Sorts into painter order and merges neighbours with one texture key.
fn coalesce(
    mut quads: Vec<TexturedQuad>,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    voxy_gameplay::sort_particles(&mut quads, |quad| quad.sort);
    quads
        .chunk_by(|left, right| left.texture == right.texture)
        .map(|run| {
            let mut batch = SpriteBatch::new(run.len());
            for item in run {
                push_sprite(&mut batch, &item.quad, item.uv, viewport)?;
            }
            Ok(TexturedMesh {
                texture: run[0].texture.clone(),
                mesh: batch.mesh()?,
            })
        })
        .collect()
}

/// Billboards with their sprite sheet frames. Untextured ones keep their place
/// in the shared depth order as draws without a key.
fn textured_batches(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    if !system.has_textured_particles() {
        return Ok(Vec::new());
    }
    let quads = visible_billboards(system, view_projection, viewport)
        .map(|(index, sort, quad)| {
            let (texture, uv) = match system.sprite_frame(index) {
                Some(uv) => (system.particle_texture(index).map(str::to_owned), uv),
                None => (None, FULL_UV),
            };
            TexturedQuad {
                sort,
                texture,
                uv,
                quad,
            }
        })
        .collect();
    coalesce(quads, viewport)
}

/// Ribbons with the texture settings captured by the live system. Untextured
/// strips keep their place in the depth order as draws without a key.
fn textured_trail_batches(
    system: &ParticleSystem,
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    if !system.has_textured_trails() {
        return Ok(Vec::new());
    }
    let mut quads = Vec::new();
    for trail in trails {
        let settings = system.trail_texture_settings(trail.particle_index);
        for quad in voxy_gameplay::particle_trail_strip_quads(
            trail,
            settings.as_ref(),
            view_projection,
            viewport,
        ) {
            quads.push(TexturedQuad {
                sort: ParticleSortItem::by_distance(quads.len(), quad.depth),
                texture: settings.as_ref().map(|settings| settings.texture.clone()),
                uv: quad.uv,
                quad: UiQuad {
                    rect: quad.rect,
                    color: quad.color,
                    rotation: quad.rotation,
                },
            });
        }
    }
    coalesce(quads, viewport)
}

/// Flat, unlit triangles of the mesh particles.
///
/// A particle is ordered by its projected centre and dropped when the centre
/// is clipped. A triangle with a clipped corner or no visible area is dropped
/// as a whole. A textured particle uses its template UVs, never the sprite
/// sheet; without a texture every UV is zero.
fn mesh_particle_batches(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    if !system.has_mesh_particles() {
        return Ok(Vec::new());
    }
    let project = |point| project_particle_point(point, view_projection, viewport);
    let mut keyed = Vec::new();
    for (index, particle) in system.particles().iter().enumerate() {
        if !system.particle_is_mesh(index) {
            continue;
        }
        if let Some((_, depth)) = project(particle.position) {
            let renderer = system.particle_renderer(index).unwrap_or_default();
            keyed.push((
                ParticleSortItem::new(index, depth, particle.age, renderer),
                index,
            ));
        }
    }
    voxy_gameplay::sort_particles(&mut keyed, |(sort, _)| *sort);

    let texture = |index| system.particle_mesh_texture(index);
    let mut batches = Vec::new();
    for run in keyed.chunk_by(|left, right| texture(left.1) == texture(right.1)) {
        let mut vertices = Vec::new();
        for &(_, index) in run {
            let Some((mesh, particle)) = system.particle_mesh_for_particle(index) else {
                continue;
            };
            let uvs = system.particle_mesh_uvs(index);
            let color = voxy_gameplay::particle_render_color(particle);
            let corners: Vec<Option<SceneVertex>> = mesh
                .transformed_vertices(particle)
                .into_iter()
                .enumerate()
                .map(|(corner, point)| {
                    let (screen, _) = project(point)?;
                    Some(SceneVertex {
                        position: [screen.x, screen.y, 0.0],
                        uv: uvs.map_or([0.0; 2], |uvs| uvs[corner]),
                        color,
                    })
                })
                .collect();
            for triangle in mesh.triangles() {
                let [Some(a), Some(b), Some(c)] = triangle.map(|corner| corners[corner as usize])
                else {
                    continue;
                };
                if is_visible_triangle(&a, &b, &c) {
                    vertices.extend([a, b, c].map(|vertex| to_clip_space(vertex, viewport)));
                }
            }
        }
        if !vertices.is_empty() {
            let count =
                u32::try_from(vertices.len()).map_err(|_| PresentationError::VertexBudget)?;
            batches.push(TexturedMesh {
                texture: texture(run[0].1).map(str::to_owned),
                mesh: SceneMesh::new(vertices, (0..count).collect())?,
            });
        }
    }
    Ok(batches)
}

/// Moves a vertex from logical pixels to the clip space every overlay draw
/// uses, the same way `Sprite::from_logical_rect` does.
fn to_clip_space(mut vertex: SceneVertex, viewport: Vec2) -> SceneVertex {
    let [x, y, _] = vertex.position;
    let point = Vec2::new(x, y) / viewport * 2.0;
    vertex.position = [point.x - 1.0, 1.0 - point.y, 0.0];
    vertex
}

fn is_visible_triangle(a: &SceneVertex, b: &SceneVertex, c: &SceneVertex) -> bool {
    let [a, b, c] = [a, b, c].map(|v| Vec2::new(v.position[0], v.position[1]));
    let area = (b - a).perp_dot(c - a).abs() * 0.5;
    area.is_finite() && area > MIN_SCREEN_TRIANGLE_AREA
}

/// The complete particle overlay of one view in painter order.
///
/// `trails` are the strips to draw here: a host that already painted untextured
/// ribbons elsewhere passes none. Without textures the ribbons and billboards
/// form a single draw.
///
/// # Errors
/// Fails when the renderer rejects the geometry.
pub fn particle_batches(
    system: &ParticleSystem,
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    let sprites = || particle_sprite_quads(system, view_projection, viewport);
    let mut batches = match (
        system.has_textured_trails(),
        system.has_textured_particles(),
    ) {
        (false, false) => untextured_mesh(&sprites(), trails, view_projection, viewport)?
            .into_iter()
            .collect(),
        (false, true) => {
            let mut batches: Vec<_> = untextured_mesh(&[], trails, view_projection, viewport)?
                .into_iter()
                .collect();
            batches.extend(textured_batches(system, view_projection, viewport)?);
            batches
        }
        (true, textured_particles) => {
            let mut batches = textured_trail_batches(system, trails, view_projection, viewport)?;
            if textured_particles {
                batches.extend(textured_batches(system, view_projection, viewport)?);
            } else {
                batches.extend(untextured_mesh(&sprites(), &[], view_projection, viewport)?);
            }
            batches
        }
    };
    batches.extend(mesh_particle_batches(system, view_projection, viewport)?);
    Ok(batches)
}

/// Texture keys the live system may draw with: active emitters, and removed
/// ones until their last particle dies.
#[must_use]
pub fn particle_texture_keys(system: &ParticleSystem) -> BTreeSet<String> {
    system
        .particle_texture_keys()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// [`particle_texture_keys`] plus every key authored in the scene, including
/// inactive emitters. For a host that loads all its images up front.
#[must_use]
pub fn particle_preload_keys(graph: &SceneGraph, system: &ParticleSystem) -> BTreeSet<String> {
    let mut keys = particle_texture_keys(system);
    for (_, emitter) in graph.components::<ParticleEmitter3D>() {
        keys.extend(emitter.texture.clone());
        keys.extend(
            emitter
                .trail
                .as_ref()
                .and_then(|trail| trail.texture.clone()),
        );
    }
    keys
}

#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod tests;
