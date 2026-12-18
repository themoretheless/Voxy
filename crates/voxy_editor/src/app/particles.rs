//! Screen-space particle overlay geometry and texture cache for the editor viewport.
use crate::prefab_authoring::AuthoringProject;
use crate::*;
use glam::{Mat4, Vec2, Vec4};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, SourcePath, SourceStamp};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES,
    MAX_DECAL_TEXTURES, ParticleSystem, ParticleTrailStrip3D,
};
use voxy_render::{
    ImageAsset, ImageLimits, SceneGeometry, SceneMesh, SceneRenderer, SceneTexture, Sprite,
    SpriteBatch, TextureFilter, TextureSampling,
};

/// One depth-keyed logical-pixel quad: `(ndc_z, [x, y, width, height], rgba, rotation)`.
type KeyedQuad = (f32, [f32; 4], [f32; 4], f32);

/// Projects a world-space point to logical screen pixels (top-left origin) plus
/// its clip depth. Points behind the camera or outside the clip volume are culled.
fn project_point(point: [f32; 3], view_projection: Mat4, viewport: Vec2) -> Option<(Vec2, f32)> {
    let clip = view_projection * Vec4::new(point[0], point[1], point[2], 1.0);
    if !clip.is_finite() || clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite()
        || ndc.x < -1.0
        || ndc.x > 1.0
        || ndc.y < -1.0
        || ndc.y > 1.0
        || ndc.z < 0.0
        || ndc.z > 1.0
    {
        return None;
    }
    Some((
        Vec2::new(
            (ndc.x * 0.5 + 0.5) * viewport.x,
            (0.5 - ndc.y * 0.5) * viewport.y,
        ),
        ndc.z,
    ))
}

/// Projects one particle quad for `renderer` to its depth-keyed logical-pixel
/// rectangle.
///
/// [`voxy_gameplay::particle_render_quad`] is the shared render-mode geometry
/// of the editor, native and browser hosts, so all three paint identical
/// rectangles, interpolation and rotation. The default `billboard` mode is
/// the legacy formula; `stretched_billboard`, `horizontal_billboard` and
/// `vertical_billboard` add the render-mode paths there.
fn particle_quad(
    particle: &voxy_gameplay::Particle3D,
    renderer: voxy_gameplay::ParticleRenderer3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<KeyedQuad> {
    let quad = voxy_gameplay::particle_render_quad(particle, renderer, view_projection, viewport)?;
    Some((quad.depth, quad.rect, quad.color, quad.rotation))
}

/// Converts exposed trail strips into depth-sorted oriented screen quads.
///
/// Each pair of consecutive vertices becomes one tapered ribbon segment: its
/// rectangle is rotated about its centre so the width axis spans the average of
/// the two vertex widths and its colour is the average of the two vertex
/// colours. Segments with an off-screen or behind-camera endpoint are culled.
fn trail_quads(
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<KeyedQuad> {
    let mut quads = Vec::new();
    for strip in trails {
        if strip.points.len() < 2 {
            continue;
        }
        let projected: Vec<Option<(Vec2, f32)>> = strip
            .points
            .iter()
            .map(|point| project_point(point.position, view_projection, viewport))
            .collect();
        for (index, pair) in strip.points.windows(2).enumerate() {
            let (Some(tail), Some(head)) = (projected[index], projected[index + 1]) else {
                continue;
            };
            let delta = head.0 - tail.0;
            let length = delta.length();
            if !length.is_finite() || length <= 1.0e-4 {
                continue;
            }
            let width = (pair[0].width + pair[1].width) * 0.5;
            if !width.is_finite() || width <= 0.0 {
                continue;
            }
            let center = (tail.0 + head.0) * 0.5;
            let mut color = [0.0; 4];
            for (channel, value) in color.iter_mut().enumerate() {
                *value = (pair[0].color[channel] + pair[1].color[channel]) * 0.5;
            }
            quads.push((
                (tail.1 + head.1) * 0.5,
                [
                    center.x - length * 0.5,
                    center.y - width * 0.5,
                    length,
                    width,
                ],
                color,
                // Sprite rotation is counter-clockwise with clip-space y up, so a
                // screen-space (y down) delta needs its vertical sign flipped.
                (-delta.y).atan2(delta.x),
            ));
        }
    }
    quads.sort_by(|left, right| right.0.total_cmp(&left.0));
    quads
}

pub(crate) fn build_mesh(
    particles: &[voxy_gameplay::Particle3D],
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let keyed: Vec<KeyedQuad> = particles
        .iter()
        .filter_map(|particle| {
            particle_quad(
                particle,
                voxy_gameplay::ParticleRenderer3D::default(),
                view_projection,
                viewport,
            )
        })
        .collect();
    build_mesh_from_quads(keyed, trails, view_projection, viewport)
}

/// Like [`build_mesh`] but resolves every particle's emitter render mode from
/// `system` (the same-owner `game.particle-renderer-3d.v1`). Untextured
/// systems with only legacy billboards produce the old mesh bit-for-bit.
pub(crate) fn build_mesh_for_system(
    system: &ParticleSystem,
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let mut keyed = Vec::with_capacity(system.len());
    for (index, particle) in system.particles().iter().enumerate() {
        if let Some(quad) = particle_quad(
            particle,
            system.particle_renderer(index).unwrap_or_default(),
            view_projection,
            viewport,
        ) {
            keyed.push(quad);
        }
    }
    build_mesh_from_quads(keyed, trails, view_projection, viewport)
}

fn build_mesh_from_quads(
    mut keyed: Vec<KeyedQuad>,
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let trail_keyed = trail_quads(trails, view_projection, viewport);
    if keyed.is_empty() && trail_keyed.is_empty() {
        return Ok(None);
    }
    keyed.sort_by(|left, right| right.0.total_cmp(&left.0));
    let mut batch = SpriteBatch::new(keyed.len() + trail_keyed.len());
    // Trails are drawn behind every sprite (painter order), depth-sorted among
    // themselves. With no trail strips this loop is empty and the legacy sprite
    // mesh is produced bit-for-bit as before.
    for (_, rect, color, rotation) in trail_keyed {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?;
        sprite.rotation = rotation;
        batch.push(sprite)?;
    }
    for (_, rect, color, rotation) in keyed {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?;
        // Sprites rotate around their center. Zero keeps the legacy quad
        // bit-for-bit because `from_logical_rect` produces the same geometry.
        sprite.rotation = rotation;
        batch.push(sprite)?;
    }
    Ok(Some(batch.mesh()?))
}

/// One depth-sorted, texture-coalesced particle billboard batch for the editor
/// overlay.
///
/// `texture` is the logical asset key returned by `ParticleSystem`; `None`
/// batches cover trails, the legacy untextured mesh and billboards of
/// untextured emitters, and draw through the editor's white fallback texture.
/// Geometry is in the same logical-pixel, top-left-origin overlay space as
/// [`build_mesh`] and carries the per-quad UV atlas rectangle, billboard
/// rotation and tint.
///
/// The viewport resolves each batch's key through [`ParticleTextures::texture`];
/// a `None` key, or a missing/undecodable entry, selects the white fallback.
pub(crate) struct ParticleSpriteBatch {
    pub(crate) texture: Option<String>,
    pub(crate) mesh: SceneMesh,
}

struct TexturedBillboard {
    depth: f32,
    texture: Option<String>,
    uv: [f32; 4],
    rect: [f32; 4],
    color: [f32; 4],
    rotation: f32,
}

/// Builds depth-sorted, texture-coalesced textured particle batches for the
/// editor viewport (the editor twin of the native player's batch builder).
///
/// Returns an empty list when no live particle is textured, so callers keep
/// the legacy untextured [`build_mesh`] path unchanged. Otherwise every
/// visible billboard — including untextured ones mixed into the same depth
/// order, as `texture: None` with full `[0, 0, 1, 1]` UVs — is emitted far to
/// near and split into contiguous runs sharing one texture key. Each quad
/// carries its `ParticleSystem::sprite_frame` UV rectangle, billboard rotation
/// and interpolated tint. Trails are not included here: [`build_overlay_batches`]
/// paints their legacy mesh before these batches.
pub(crate) fn build_textured_batches(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<ParticleSpriteBatch>, EditorError> {
    if !system.has_textured_particles() {
        return Ok(Vec::new());
    }
    let mut keyed = Vec::with_capacity(system.particles().len());
    for (index, particle) in system.particles().iter().enumerate() {
        let Some((depth, rect, color, rotation)) = particle_quad(
            particle,
            system.particle_renderer(index).unwrap_or_default(),
            view_projection,
            viewport,
        ) else {
            continue;
        };
        let (texture, uv) = match system.sprite_frame(index) {
            Some(uv) => (system.particle_texture(index).map(str::to_owned), uv),
            None => (None, [0.0, 0.0, 1.0, 1.0]),
        };
        keyed.push(TexturedBillboard {
            depth,
            texture,
            uv,
            rect,
            color,
            rotation,
        });
    }
    keyed.sort_by(|left, right| right.depth.total_cmp(&left.depth));
    let mut batches = Vec::new();
    let mut start = 0;
    while start < keyed.len() {
        let mut end = start + 1;
        while end < keyed.len() && keyed[end].texture == keyed[start].texture {
            end += 1;
        }
        let mut batch = SpriteBatch::new(end - start);
        for item in &keyed[start..end] {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(item.rect[0], item.rect[1]),
                Vec2::new(item.rect[2], item.rect[3]),
                viewport,
                item.color,
            )?;
            sprite.rotation = item.rotation;
            sprite.uv_min = Vec2::new(item.uv[0], item.uv[1]);
            sprite.uv_max = Vec2::new(item.uv[2], item.uv[3]);
            batch.push(sprite)?;
        }
        batches.push(ParticleSpriteBatch {
            texture: keyed[start].texture.clone(),
            mesh: batch.mesh()?,
        });
        start = end;
    }
    Ok(batches)
}

/// Complete particle overlay painter list for one viewport.
///
/// Untextured systems return exactly the legacy single [`build_mesh`] mesh as
/// one `texture: None` batch, so the old white-quad path stays bit-for-bit
/// identical. Once any live particle is textured, the optional trail-only mesh
/// is emitted first (trails always paint behind billboards) followed by the
/// depth-sorted, texture-coalesced batches from [`build_textured_batches`],
/// which include untextured billboards in the same depth order. A `None` key
/// resolves through the viewport's white fallback.
pub(crate) fn build_overlay_batches(
    system: &ParticleSystem,
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<ParticleSpriteBatch>, EditorError> {
    if !system.has_textured_particles() {
        return Ok(
            build_mesh_for_system(system, trails, view_projection, viewport)?
                .map(|mesh| ParticleSpriteBatch {
                    texture: None,
                    mesh,
                })
                .into_iter()
                .collect(),
        );
    }
    let mut batches = Vec::new();
    if let Some(mesh) = build_mesh(&[], trails, view_projection, viewport)? {
        batches.push(ParticleSpriteBatch {
            texture: None,
            mesh,
        });
    }
    batches.extend(build_textured_batches(system, view_projection, viewport)?);
    Ok(batches)
}

/// One uploaded particle overlay draw: its geometry plus the logical texture
/// key the viewport resolves through [`ParticleTextures`] (falling back to the
/// white viewport texture) when assembling `SceneDraw`s in painter order.
#[derive(Debug)]
pub(crate) struct UploadedParticleBatch {
    pub(crate) texture: Option<String>,
    pub(crate) geometry: SceneGeometry,
}

/// Texture keys the editor should load for the live particle system: active
/// emitters plus retired emitters that still own particles, before the first
/// texture is drawn.
pub(crate) fn particle_texture_keys(system: &ParticleSystem) -> BTreeSet<String> {
    system
        .particle_texture_keys()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn particle_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

fn particle_texture_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

/// Uploaded RGBA8 mip-chain bytes: base level plus every mip level produced by
/// `ImageAsset::mip_chain` (matching linear mip sampling).
fn particle_texture_mip_bytes(width: u32, height: u32) -> u64 {
    let (mut width, mut height) = (u64::from(width), u64::from(height));
    let mut bytes = 0_u64;
    loop {
        bytes = bytes.saturating_add(width.saturating_mul(height).saturating_mul(4));
        if width <= 1 && height <= 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ParticleTextureStamp {
    #[default]
    Missing,
    Present(SourceStamp),
    Unreadable,
}

fn particle_texture_stamp(
    provider: &AssetSourceProvider,
    id: &AssetId,
    limit: usize,
) -> ParticleTextureStamp {
    match provider.source_stamp(id, limit) {
        Ok(Some(stamp)) => ParticleTextureStamp::Present(stamp),
        Ok(None) => ParticleTextureStamp::Missing,
        Err(_) => ParticleTextureStamp::Unreadable,
    }
}

#[derive(Debug, Clone)]
struct CachedParticleTexture {
    source: String,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint: Option<[u8; 32]>,
    stamp: ParticleTextureStamp,
    bytes: u64,
    texture: Option<Arc<SceneTexture>>,
}

/// Per-viewport particle billboard texture cache. Keys come from
/// [`particle_texture_keys`] (active emitters, retired emitters with live
/// particles and not-yet-spawned preloads) and are resolved through the project
/// asset manifest, or directly as a project-relative path without a manifest.
///
/// The cache mirrors the editor decal texture cache: entries are evicted when
/// unreferenced, reload when their cheap source stamp changes, and missing,
/// undecodable or over-limit images stay cached as `None` so the viewport uses
/// its white fallback without retrying them every frame. Count and uploaded
/// RGBA8 mip-chain byte budgets are enforced per refresh.
#[derive(Debug, Default)]
pub(crate) struct ParticleTextures {
    manifest_checked: bool,
    direct: bool,
    manifest_id: Option<AssetId>,
    manifest_stamp: ParticleTextureStamp,
    locations: Option<AssetLocations>,
    /// Test override; production uses `MAX_DECAL_TEXTURE_PIXEL_BYTES`.
    byte_budget: Option<u64>,
    entries: BTreeMap<String, CachedParticleTexture>,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint_calls: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    read_calls: u64,
}

impl ParticleTextures {
    pub(crate) fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        self.uploaded(key).unwrap_or(fallback)
    }

    fn uploaded(&self, key: Option<&str>) -> Option<&SceneTexture> {
        key.and_then(|key| self.entries.get(key))
            .and_then(|entry| entry.texture.as_deref())
    }

    fn refresh_manifest(&mut self, project: &AuthoringProject) {
        let direct = project.manifest.is_none();
        if direct {
            if self.manifest_checked && self.direct {
                return;
            }
            self.manifest_checked = true;
            self.direct = true;
            self.manifest_id = None;
            self.manifest_stamp = ParticleTextureStamp::Missing;
            self.locations = None;
            return;
        }
        let manifest = project.manifest.as_ref().expect("manifest checked present");
        let stamp = particle_texture_stamp(&project.provider, manifest, 65_536);
        if self.manifest_checked
            && !self.direct
            && self.manifest_id.as_ref() == Some(manifest)
            && self.manifest_stamp == stamp
        {
            return;
        }
        self.manifest_checked = true;
        self.direct = false;
        self.manifest_id = Some(manifest.clone());
        self.manifest_stamp = stamp;
        self.locations = if matches!(stamp, ParticleTextureStamp::Present(_)) {
            self.fingerprint_calls += 1;
            let verified = project.provider.fingerprint(manifest, 65_536).is_ok();
            if verified {
                self.read_calls += 1;
                project
                    .provider
                    .read(manifest, 65_536)
                    .ok()
                    .and_then(|bytes| std::str::from_utf8(&bytes).ok().map(str::to_owned))
                    .and_then(|text| AssetLocations::from_json(&text, 128, 65_536, 65_536).ok())
            } else {
                None
            }
        } else {
            None
        };
    }

    fn resolve_source(&self, key: &str) -> Option<SourcePath> {
        if self.direct {
            return SourcePath::new(key).ok();
        }
        self.locations
            .as_ref()
            .and_then(|locations| locations.source(&AssetId(key.to_owned())).cloned())
    }

    pub(crate) fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &AuthoringProject,
        keys: &BTreeSet<String>,
    ) -> Result<(), EditorError> {
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err("particle texture count budget exceeded".into());
        }
        if keys.is_empty() {
            self.entries.clear();
            return Ok(());
        }
        self.refresh_manifest(project);
        let budget = self.byte_budget.unwrap_or(MAX_DECAL_TEXTURE_PIXEL_BYTES);
        let mut next = BTreeMap::new();
        let mut decoded_bytes = 0_u64;
        for key in keys {
            let Some(source) = self.resolve_source(key) else {
                continue;
            };
            let source_id = source.observation_id();
            let stamp = particle_texture_stamp(
                &project.provider,
                &source_id,
                MAX_DECAL_TEXTURE_SOURCE_BYTES,
            );
            if let Some(previous) = self.entries.get(key)
                && previous.source == source.as_str()
                && previous.stamp == stamp
            {
                decoded_bytes = decoded_bytes.saturating_add(previous.bytes);
                if decoded_bytes > budget {
                    return Err("particle texture byte budget exceeded".into());
                }
                next.insert(key.clone(), previous.clone());
                continue;
            }
            let fingerprint = if matches!(stamp, ParticleTextureStamp::Present(_)) {
                self.fingerprint_calls += 1;
                project
                    .provider
                    .fingerprint(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                    .ok()
            } else {
                None
            };
            let mut texture = None;
            let mut bytes = 0_u64;
            if matches!(stamp, ParticleTextureStamp::Present(_))
                && fingerprint.is_some()
                && let Ok(raw) = {
                    self.read_calls += 1;
                    project
                        .provider
                        .read(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                }
                && let Ok(image) = ImageAsset::decode(&raw, particle_image_limits())
            {
                bytes = particle_texture_mip_bytes(image.width(), image.height());
                decoded_bytes = decoded_bytes.saturating_add(bytes);
                if decoded_bytes > budget {
                    return Err("particle texture byte budget exceeded".into());
                }
                let uploaded = renderer
                    .upload_image_mips(
                        device,
                        queue,
                        &image.mip_chain(),
                        particle_texture_sampling(),
                    )
                    .map_err(|error| EditorError::from(error.to_string()))?;
                texture = Some(Arc::new(uploaded));
            }
            next.insert(
                key.clone(),
                CachedParticleTexture {
                    source: source.as_str().to_owned(),
                    fingerprint,
                    stamp,
                    bytes,
                    texture,
                },
            );
        }
        self.entries = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::ParticleTrailVertex3D;

    fn particle() -> voxy_gameplay::Particle3D {
        voxy_gameplay::Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        }
    }

    fn vertex(position: [f32; 3], color: [f32; 4], width: f32) -> ParticleTrailVertex3D {
        ParticleTrailVertex3D {
            position,
            color,
            width,
        }
    }

    fn logical(vertex: &voxy_render::SceneVertex, viewport: Vec2) -> Vec2 {
        Vec2::new(
            (vertex.position[0] * 0.5 + 0.5) * viewport.x,
            (0.5 - vertex.position[1] * 0.5) * viewport.y,
        )
    }

    #[test]
    fn particle_mesh_projects_screen_quads() {
        let particle = particle();
        let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        let offscreen = voxy_gameplay::Particle3D {
            position: [2.0, 0.0, 0.5],
            ..particle
        };
        assert!(
            build_mesh(&[offscreen], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn particle_mesh_rotates_billboards_around_their_center() {
        let particle = voxy_gameplay::Particle3D {
            rotation: std::f32::consts::FRAC_PI_2,
            ..particle()
        };
        let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        let first = mesh.vertices()[0].position;
        assert!((first[0] - 0.1).abs() < 1e-6);
        assert!((first[1] + 0.1).abs() < 1e-6);
        let center: Vec2 = mesh.vertices().iter().fold(Vec2::ZERO, |sum, vertex| {
            sum + Vec2::new(vertex.position[0], vertex.position[1])
        }) / 4.0;
        assert!(center.length() < 1e-6);
        let unrotated = voxy_gameplay::Particle3D {
            rotation: 0.0,
            ..particle
        };
        let legacy = build_mesh(&[unrotated], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert!((legacy.vertices()[0].position[0] + 0.1).abs() < 1e-6);
        assert!((legacy.vertices()[0].position[1] + 0.1).abs() < 1e-6);
    }

    #[test]
    fn particle_trails_project_tapered_quads_behind_sprites() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
                vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
            ],
        };
        let particle = voxy_gameplay::Particle3D {
            size: 2.0,
            end_size: 2.0,
            ..particle()
        };
        let mesh = build_mesh(&[particle], &[strip], Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 8, "trail quad plus sprite quad");
        assert_eq!(mesh.indices().len(), 12);
        assert!(
            mesh.indices()[..6].iter().all(|index| *index < 4),
            "trail quad is drawn before the sprite"
        );
        // The trail spans x -0.5..0.5 with a mean width of 2 logical pixels and
        // the average of the two endpoint colors.
        for vertex in &mesh.vertices()[..4] {
            let point = logical(vertex, viewport);
            assert!((point.x - 50.0).abs() <= 25.0 + 1e-3);
            assert!((point.y - 50.0).abs() <= 1.0 + 1e-3);
            assert_eq!(vertex.color, [0.5, 0.0, 0.5, 0.5]);
        }
        let center: Vec2 = mesh.vertices()[..4]
            .iter()
            .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
            / 4.0;
        assert!(center.distance(Vec2::new(50.0, 50.0)) < 1e-4);
        // The sprite still covers its own 2x2 logical-pixel quad on top.
        for vertex in &mesh.vertices()[4..] {
            assert!((logical(vertex, viewport) - center).length() <= 2.0);
        }
    }

    #[test]
    fn particle_trail_quads_follow_diagonal_direction_and_cull_offscreen() {
        let viewport = Vec2::new(100.0, 100.0);
        // Screen points: tail (40, 50) -> head (50, 40), i.e. up-and-right.
        let strip = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.2, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([0.0, 0.2, 0.5], [1.0; 4], 2.0),
            ],
        };
        let mesh = build_mesh(&[], std::slice::from_ref(&strip), Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let center: Vec2 = mesh
            .vertices()
            .iter()
            .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
            / 4.0;
        assert!(center.distance(Vec2::new(45.0, 45.0)) < 1e-3);
        let direction = Vec2::new(1.0, -1.0).normalize();
        let farthest = mesh
            .vertices()
            .iter()
            .map(|vertex| (logical(vertex, viewport) - center).dot(direction))
            .fold(0.0_f32, f32::max);
        // Half the diagonal span; the rotated width axis is perpendicular.
        let expected = (200.0_f32).sqrt() * 0.5;
        assert!((farthest - expected).abs() < 1e-2);

        let offscreen = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([3.0, 0.0, 0.5], [1.0; 4], 2.0),
            ],
        };
        assert!(
            build_mesh(&[], &[offscreen], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
        let behind = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
                vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
            ],
        };
        assert!(
            build_mesh(&[], &[behind], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
        // Degenerate zero-width and single-point strips produce no geometry.
        let zero = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
                vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
            ],
        };
        let single = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
        };
        assert!(
            build_mesh(&[], &[zero, single], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
    }

    fn textured_system(emitters: &[(f32, &str)]) -> ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (z, json) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new(0.0, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
        }
        ParticleSystem::build(&scene, 64).unwrap()
    }

    fn uv_range(vertices: &[voxy_render::SceneVertex]) -> [f32; 4] {
        let mut range = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for vertex in vertices {
            range[0] = range[0].min(vertex.uv[0]);
            range[1] = range[1].min(vertex.uv[1]);
            range[2] = range[2].max(vertex.uv[0]);
            range[3] = range[3].max(vertex.uv[1]);
        }
        range
    }

    const EDITOR_SPARK: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,0.5,0.25,1.0],"size":10.0,"initial_burst":1,
        "texture":"fx/spark","texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;
    const EDITOR_SMOKE: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[0.25,0.5,1.0,0.8],"size":10.0,"initial_burst":1,"texture":"fx/smoke"}"#;
    const EDITOR_DUST: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,1.0,1.0,1.0],"size":10.0,"initial_burst":1}"#;

    #[test]
    fn editor_textured_batches_map_uv_rotation_tint_and_depth_order() {
        let system = textured_system(&[(0.2, EDITOR_SPARK), (0.8, EDITOR_SMOKE)]);
        assert_eq!(system.len(), 2);
        assert!(system.has_textured_particles());
        let batches =
            build_textured_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 2);
        // Far smoke first, near spark second (same painter order as native).
        assert_eq!(batches[0].texture.as_deref(), Some("fx/smoke"));
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[1].mesh.vertices().len(), 4);
        for (vertex, expected_uv) in
            batches[1]
                .mesh
                .vertices()
                .iter()
                .zip([[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]])
        {
            for (actual, expected) in vertex.uv.iter().zip(expected_uv) {
                assert!((actual - expected).abs() < 1e-6, "{:?}", vertex.uv);
            }
        }
        for vertex in batches[1].mesh.vertices() {
            assert_eq!(vertex.color, [1.0, 0.5, 0.25, 1.0]);
            assert!((vertex.position[0].abs() - 0.1).abs() < 1e-6);
            assert!((vertex.position[1].abs() - 0.1).abs() < 1e-6);
        }
        assert_eq!(
            uv_range(batches[0].mesh.vertices()),
            [0.0, 0.0, 1.0, 1.0],
            "a textured billboard without a sheet samples the whole texture"
        );

        // Rotated textured billboard: the top-left corner rotates by 1.25 rad.
        let system = textured_system(&[(
            0.5,
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":1,"rotation_min":1.25,"rotation_max":1.25,
                "texture":"fx/spark"}"#,
        )]);
        let batches =
            build_textured_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 1);
        let first = Vec2::from_array([
            batches[0].mesh.vertices()[0].position[0],
            batches[0].mesh.vertices()[0].position[1],
        ]);
        let expected = Vec2::new(
            -0.1 * 1.25f32.cos() + 0.1 * 1.25f32.sin(),
            -0.1 * 1.25f32.sin() - 0.1 * 1.25f32.cos(),
        );
        assert!(first.distance(expected) < 1e-5, "{first:?} != {expected:?}");
    }

    #[test]
    fn editor_textured_batches_keep_the_legacy_path_and_coalesce_texture_runs() {
        // Untextured systems keep the legacy build_mesh path: no texture
        // batches, bit-for-bit old geometry.
        let plain = textured_system(&[(0.5, EDITOR_DUST)]);
        assert!(!plain.has_textured_particles());
        assert!(
            build_textured_batches(&plain, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_empty()
        );
        let legacy = build_mesh(
            plain.particles(),
            &[],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        )
        .unwrap()
        .unwrap();
        assert_eq!(legacy.vertices().len(), 4);

        // Mixed depths: far untextured (None texture, full UV) then near spark.
        let mixed = textured_system(&[(0.2, EDITOR_SPARK), (0.8, EDITOR_DUST)]);
        let batches =
            build_textured_batches(&mixed, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);

        // Two particles on one textured emitter share a run and each carries
        // the sprite frame selected for its own random-start key.
        let shared = textured_system(&[(
            0.5,
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":8,"texture":"fx/spark",
                "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4,
                                 "random_start":true}}"#,
        )]);
        let batches =
            build_textured_batches(&shared, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].mesh.vertices().len(), 8 * 4);
        let mut distinct_cells = std::collections::BTreeSet::new();
        for index in 0..shared.len() {
            let frame = shared.sprite_frame(index).unwrap();
            let range = uv_range(&batches[0].mesh.vertices()[index * 4..index * 4 + 4]);
            for (actual, expected) in range.into_iter().zip(frame) {
                assert!((actual - expected).abs() < 1e-6);
            }
            distinct_cells.insert([frame[0].to_bits(), frame[1].to_bits()]);
        }
        assert!(distinct_cells.len() > 1);
        assert_eq!(
            particle_texture_keys(&shared)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/spark".to_owned()]
        );
    }

    #[test]
    fn editor_particle_texture_keys_preload_before_the_first_spawn() {
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload"}"#,
        )
        .unwrap();
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert_eq!(
            particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/preload".to_owned()]
        );
    }

    fn trail_strip() -> ParticleTrailStrip3D {
        ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
                vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
            ],
        }
    }

    /// Exact float bits plus indices, so legacy parity is bit-for-bit, not
    /// approximate equality.
    fn mesh_bits(mesh: &SceneMesh) -> (Vec<[u32; 9]>, Vec<u32>) {
        let vertices = mesh
            .vertices()
            .iter()
            .map(|vertex| {
                [
                    vertex.position[0].to_bits(),
                    vertex.position[1].to_bits(),
                    vertex.position[2].to_bits(),
                    vertex.uv[0].to_bits(),
                    vertex.uv[1].to_bits(),
                    vertex.color[0].to_bits(),
                    vertex.color[1].to_bits(),
                    vertex.color[2].to_bits(),
                    vertex.color[3].to_bits(),
                ]
            })
            .collect();
        (vertices, mesh.indices().to_vec())
    }

    #[test]
    fn editor_overlay_batches_keep_untextured_legacy_geometry_bit_identical() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = textured_system(&[(0.5, EDITOR_DUST)]);
        let trails = vec![trail_strip()];
        let legacy = build_mesh(system.particles(), &trails, Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        let batches = build_overlay_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture, None);
        assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy));

        // A textured emitter that has only preloaded keys (nothing spawned
        // yet) must not switch the untextured path to textured batches.
        let preload = textured_system(&[
            (0.5, EDITOR_DUST),
            (
                0.2,
                r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload"}"#,
            ),
        ]);
        assert!(!preload.has_textured_particles());
        assert_eq!(
            particle_texture_keys(&preload)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/preload".to_owned()]
        );
        let batches = build_overlay_batches(&preload, &trails, Mat4::IDENTITY, viewport).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture, None);
        assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy));

        // No particles and no trails produce no overlay batch, as before.
        let empty = textured_system(&[]);
        assert!(
            build_overlay_batches(&empty, &[], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn editor_overlay_batches_paint_trails_before_mixed_textured_billboards() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = textured_system(&[(0.2, EDITOR_SPARK), (0.8, EDITOR_DUST)]);
        let trails = vec![trail_strip()];
        let trail_mesh = build_mesh(&[], &trails, Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        let batches = build_overlay_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
        assert_eq!(batches.len(), 3, "trail, far untextured, near textured");
        assert_eq!(batches[0].texture, None);
        assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&trail_mesh));
        assert_eq!(batches[1].texture, None);
        assert_eq!(batches[1].mesh.vertices().len(), 4);
        assert_eq!(batches[2].texture.as_deref(), Some("fx/spark"));
        assert_eq!(batches[2].mesh.vertices().len(), 4);

        // Without trails the same depth order is emitted with no empty trail
        // batch, so textured systems do not gain a blank draw.
        let batches = build_overlay_batches(&system, &[], Mat4::IDENTITY, viewport).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
    }

    #[test]
    fn editor_particle_texture_keys_cover_retired_emitters_until_their_particles_die() {
        let mut scene = voxy_scene::SceneGraph::new(8);
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":0.4,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":1,"texture":"fx/retired"}"#,
        )
        .unwrap();
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let keys = |system: &ParticleSystem| {
            particle_texture_keys(system)
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&system), vec!["fx/retired".to_owned()]);
        assert!(system.remove(&mut scene, owner).unwrap());
        assert_eq!(system.len(), 1, "retired emitter keeps its live particle");
        assert_eq!(keys(&system), vec!["fx/retired".to_owned()]);
        let batches =
            build_overlay_batches(&system, &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/retired"));

        for _ in 0..8 {
            system.step(&scene, 0.1).unwrap();
        }
        assert!(system.is_empty());
        system.sync(&scene).unwrap();
        assert!(
            keys(&system).is_empty(),
            "texture key is released after the last retired particle dies"
        );
    }

    #[test]
    fn editor_particle_textures_keep_missing_and_failed_entries_on_the_fallback() {
        let mut textures = ParticleTextures::default();
        assert!(textures.uploaded(None).is_none());
        assert!(textures.uploaded(Some("fx/missing")).is_none());
        textures.entries.insert(
            "fx/broken".to_owned(),
            CachedParticleTexture {
                source: "fx/broken".to_owned(),
                fingerprint: None,
                stamp: ParticleTextureStamp::Missing,
                bytes: 0,
                texture: None,
            },
        );
        assert!(textures.uploaded(Some("fx/broken")).is_none());
        assert!(textures.uploaded(Some("fx/missing")).is_none());
    }

    #[test]
    fn editor_particle_texture_mip_bytes_cover_base_and_mip_levels() {
        assert_eq!(particle_texture_mip_bytes(1, 1), 4);
        assert_eq!(particle_texture_mip_bytes(2, 1), 12);
        assert_eq!(particle_texture_mip_bytes(8, 8), 340);
        assert_eq!(particle_texture_mip_bytes(4096, 4096), 89_478_484);
    }

    #[test]
    #[ignore = "requires a physical GPU adapter"]
    #[expect(
        clippy::too_many_lines,
        reason = "covers load, reload, fallback, eviction and count/byte budgets"
    )]
    fn editor_particle_texture_cache_loads_reloads_falls_back_and_bounds() {
        let root = std::env::temp_dir().join(format!(
            "voxy-editor-particles-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("textures")).unwrap();
        std::fs::write(
            root.join("textures/burn.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
            ),
        )
        .unwrap();
        std::fs::write(
            root.join("textures/soot.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
            ),
        )
        .unwrap();
        std::fs::write(root.join("textures/broken.png"), b"not a png").unwrap();
        let project = AuthoringProject::new(&root, &crate::InputRecipe::Direct).unwrap();
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let renderer = voxy_render::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let white = renderer
            .upload_texture(&device, &queue, 1, 1, &[255; 4])
            .unwrap();

        let system = textured_system(&[(
            0.5,
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":1,"texture":"textures/burn.png"}"#,
        )]);
        let keys = particle_texture_keys(&system);
        assert_eq!(
            keys.iter().map(String::as_str).collect::<Vec<_>>(),
            ["textures/burn.png"]
        );
        let mut cache = ParticleTextures::default();
        cache
            .refresh(&renderer, &device, &queue, &project, &keys)
            .unwrap();
        assert!(cache.entries["textures/burn.png"].texture.is_some());
        assert_eq!(cache.entries["textures/burn.png"].bytes, 340);
        assert!(cache.entries["textures/burn.png"].fingerprint.is_some());
        let first = Arc::clone(cache.entries["textures/burn.png"].texture.as_ref().unwrap());
        assert!(std::ptr::eq(
            cache.texture(Some("textures/burn.png"), &white),
            first.as_ref()
        ));

        // Unchanged frames reuse the cached handle without hashing or reading.
        let unchanged = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &keys)
            .unwrap();
        assert_eq!((cache.fingerprint_calls, cache.read_calls), unchanged);
        assert!(Arc::ptr_eq(
            &first,
            cache.entries["textures/burn.png"].texture.as_ref().unwrap()
        ));

        // Missing and broken images remain cached as `None`, draw with the
        // white fallback and are not retried every frame.
        let mut fallback_keys = keys.clone();
        fallback_keys.insert("textures/broken.png".to_owned());
        fallback_keys.insert("textures/missing.png".to_owned());
        cache
            .refresh(&renderer, &device, &queue, &project, &fallback_keys)
            .unwrap();
        assert!(cache.entries["textures/broken.png"].texture.is_none());
        assert!(cache.entries["textures/missing.png"].texture.is_none());
        assert!(std::ptr::eq(
            cache.texture(Some("textures/broken.png"), &white),
            std::ptr::from_ref(&white)
        ));
        assert!(std::ptr::eq(
            cache.texture(Some("textures/missing.png"), &white),
            std::ptr::from_ref(&white)
        ));
        assert!(std::ptr::eq(
            cache.texture(None, &white),
            std::ptr::from_ref(&white)
        ));
        let fallback_loaded = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &fallback_keys)
            .unwrap();
        assert_eq!((cache.fingerprint_calls, cache.read_calls), fallback_loaded);

        // Replacing a texture asset file reloads it on the next refresh.
        std::fs::write(
            root.join("textures/burn.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
            ),
        )
        .unwrap();
        let before_reload = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &fallback_keys)
            .unwrap();
        assert_eq!(
            (cache.fingerprint_calls, cache.read_calls),
            (before_reload.0 + 1, before_reload.1 + 1)
        );
        assert!(!Arc::ptr_eq(
            &first,
            cache.entries["textures/burn.png"].texture.as_ref().unwrap()
        ));

        // Changing the referenced key set evicts unreferenced entries.
        let only_soot = BTreeSet::from(["textures/soot.png".to_owned()]);
        cache
            .refresh(&renderer, &device, &queue, &project, &only_soot)
            .unwrap();
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries["textures/soot.png"].texture.is_some());

        // The count budget is checked before any read/upload work.
        let too_many: BTreeSet<String> = (0..=MAX_DECAL_TEXTURES)
            .map(|index| format!("texture-{index}"))
            .collect();
        assert_eq!(
            cache
                .refresh(&renderer, &device, &queue, &project, &too_many)
                .unwrap_err()
                .to_string(),
            "particle texture count budget exceeded"
        );
        // Two 8x8 textures are 340 mip-chain bytes each; a reduced budget
        // rejects the cross-texture total before replacing entries.
        cache.byte_budget = Some(600);
        let both = BTreeSet::from([
            "textures/soot.png".to_owned(),
            "textures/burn.png".to_owned(),
        ]);
        assert_eq!(
            cache
                .refresh(&renderer, &device, &queue, &project, &both)
                .unwrap_err()
                .to_string(),
            "particle texture byte budget exceeded"
        );
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries["textures/soot.png"].texture.is_some());
        std::fs::remove_dir_all(root).ok();
    }

    fn render_mode_renderer(json: &str) -> voxy_gameplay::ParticleRenderer3D {
        serde_json::from_str(json).unwrap()
    }

    fn render_mode_vp(top_down: bool) -> Mat4 {
        use glam::camera::rh::{proj::directx, view::look_at_mat4};
        let view = if top_down {
            look_at_mat4(
                glam::Vec3::new(0.0, 5.0, 0.0),
                glam::Vec3::ZERO,
                glam::Vec3::new(0.0, 0.0, -1.0),
            )
        } else {
            look_at_mat4(
                glam::Vec3::new(0.0, 0.0, 5.0),
                glam::Vec3::ZERO,
                glam::Vec3::Y,
            )
        };
        directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0) * view
    }

    fn render_mode_system(renderers: &[Option<&str>]) -> ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (index, renderer) in renderers.iter().enumerate() {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new((index as f32 - 1.0) * 1.5, 0.0, 0.0),
                        ..Default::default()
                    },
                )
                .unwrap();
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
                r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                    "gravity":0.0,"size":10.0,"initial_burst":1}"#,
            )
            .unwrap();
            scene.insert_component(owner, emitter).unwrap();
            if let Some(json) = renderer {
                scene
                    .insert_component(owner, render_mode_renderer(json))
                    .unwrap();
            }
        }
        ParticleSystem::build(&scene, 64).unwrap()
    }

    #[test]
    fn editor_particle_quads_cover_every_render_mode_and_cull_corners() {
        let viewport = Vec2::new(100.0, 100.0);
        let mut moving = particle();
        moving.position = [0.0, 0.0, 0.0];
        moving.velocity = [1.0, 0.0, 0.0];
        moving.rotation = 0.5;

        let billboard = particle_quad(
            &moving,
            voxy_gameplay::ParticleRenderer3D::default(),
            Mat4::IDENTITY,
            viewport,
        )
        .unwrap();
        assert_eq!(billboard.1, [45.0, 45.0, 10.0, 10.0]);
        assert_eq!(billboard.3, 0.5);

        // Identity projection: +X velocity stretches along screen +X to
        // size * length_scale * speed = 10 * 2 * 1 = 20 px, width stays 10.
        let stretched = particle_quad(
            &moving,
            render_mode_renderer(r#"{"render_mode":"stretched_billboard"}"#),
            Mat4::IDENTITY,
            viewport,
        )
        .unwrap();
        assert_eq!(stretched.1, [40.0, 45.0, 20.0, 10.0]);
        // Velocity direction (0) plus the particle's own rotation (0.5).
        assert_eq!(stretched.3, 0.5);

        // Vertical: front camera, upright 10 px quad; a rolled view would
        // rotate it, matched by the shared geometry tests.
        let vertical = particle_quad(
            &moving,
            render_mode_renderer(r#"{"render_mode":"vertical_billboard"}"#),
            render_mode_vp(false),
            viewport,
        )
        .unwrap();
        for (actual, expected) in vertical.1.iter().zip([45.0, 45.0, 10.0, 10.0]) {
            assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
        }
        assert!(vertical.3.abs() < 1e-4);

        // Horizontal: top-down camera, the XZ plane becomes a 10 px square;
        // camera_scale doubles its projected edge length.
        let horizontal = particle_quad(
            &moving,
            render_mode_renderer(r#"{"render_mode":"horizontal_billboard"}"#),
            render_mode_vp(true),
            viewport,
        )
        .unwrap();
        for (actual, expected) in horizontal.1.iter().zip([45.0, 45.0, 10.0, 10.0]) {
            assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
        }
        let scaled = particle_quad(
            &moving,
            render_mode_renderer(r#"{"render_mode":"horizontal_billboard","camera_scale":2.0}"#),
            render_mode_vp(true),
            viewport,
        )
        .unwrap();
        assert!((scaled.1[2] - 20.0).abs() < 1e-3);
        assert!((scaled.1[3] - 20.0).abs() < 1e-3);

        // The XZ plane is edge-on from the front camera, and a particle
        // behind the camera is culled outright.
        assert!(
            particle_quad(
                &moving,
                render_mode_renderer(r#"{"render_mode":"horizontal_billboard"}"#),
                render_mode_vp(false),
                viewport,
            )
            .is_none()
        );
        let mut behind = moving;
        behind.position = [0.0, 0.0, 6.0];
        assert!(
            particle_quad(
                &behind,
                render_mode_renderer(r#"{"render_mode":"vertical_billboard"}"#),
                render_mode_vp(false),
                viewport,
            )
            .is_none()
        );
    }

    #[test]
    fn editor_overlay_batches_follow_per_particle_render_modes_and_keep_billboard_parity() {
        let viewport = Vec2::new(100.0, 100.0);
        let vp = render_mode_vp(false);
        let system = render_mode_system(&[
            None,
            Some(r#"{"render_mode":"stretched_billboard"}"#),
            Some(r#"{"render_mode":"vertical_billboard"}"#),
        ]);
        assert_eq!(system.len(), 3);
        let batches = build_overlay_batches(&system, &[], vp, viewport).unwrap();
        assert_eq!(batches.len(), 1);
        assert!(batches[0].texture.is_none());
        let vertices = batches[0].mesh.vertices();
        assert_eq!(vertices.len(), 12);
        // Same depth, so painter order is particle order: billboard (x=-1.5),
        // stretched (x=0), vertical (x=1.5). Convert clip x back to logical px.
        let span = |range: std::ops::Range<usize>| {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for vertex in &vertices[range] {
                let x = (vertex.position[0] * 0.5 + 0.5) * viewport.x;
                min = min.min(x);
                max = max.max(x);
            }
            (min, max)
        };
        let billboard = span(0..4);
        assert!(
            (billboard.1 - billboard.0 - 10.0).abs() < 0.05,
            "{billboard:?}"
        );
        let stretched = span(4..8);
        assert!(
            (stretched.1 - stretched.0 - 20.0).abs() < 0.05,
            "{stretched:?}"
        );
        let vertical = span(8..12);
        assert!(
            (vertical.1 - vertical.0 - 10.0).abs() < 0.05,
            "{vertical:?}"
        );
        assert!(billboard.1 < stretched.0 && stretched.1 < vertical.0);

        // An explicit all-default renderer keeps the legacy untextured mesh
        // bit-for-bit (vertex words and index buffer).
        let plain = render_mode_system(&[None, None]);
        let explicit = render_mode_system(&[Some("{}"), Some("{}")]);
        let plain_mesh = build_overlay_batches(&plain, &[], vp, viewport).unwrap();
        let explicit_mesh = build_overlay_batches(&explicit, &[], vp, viewport).unwrap();
        assert_eq!(
            mesh_bits(&plain_mesh[0].mesh),
            mesh_bits(&explicit_mesh[0].mesh)
        );
        let legacy = build_mesh(plain.particles(), &[], vp, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(mesh_bits(&plain_mesh[0].mesh), mesh_bits(&legacy));
    }

    #[test]
    fn editor_textured_batches_use_render_mode_geometry() {
        let viewport = Vec2::new(100.0, 100.0);
        let vp = render_mode_vp(false);
        let mut scene = voxy_scene::SceneGraph::new(8);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                "gravity":0.0,"size":10.0,"initial_burst":1,"texture":"fx/spark"}"#,
        )
        .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        scene
            .insert_component(
                owner,
                render_mode_renderer(r#"{"render_mode":"stretched_billboard"}"#),
            )
            .unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        let batches = build_textured_batches(&system, vp, viewport).unwrap();
        assert_eq!(batches.len(), 1);
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in batches[0].mesh.vertices() {
            let x = (vertex.position[0] * 0.5 + 0.5) * viewport.x;
            min = min.min(x);
            max = max.max(x);
        }
        assert!((max - min - 20.0).abs() < 1e-3, "{min}..{max}");
        assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
    }
}
