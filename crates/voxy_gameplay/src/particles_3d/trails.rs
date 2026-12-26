//! Optional Unity `TrailModule`-like ribbons attached to live particles.
//!
//! A trail is recorded in parallel with the particle list without adding a
//! field to [`Particle3D`]: every simulation step the particle's world-space
//! position is appended when it moved at least `min_vertex_distance` from the
//! previous sample. Histories keep at most `max_points` vertices and drop
//! vertices whose particle age is older than `lifetime` seconds. The history is
//! removed together with its particle, and pausing freezes both.
//!
//! With `Local` simulation space every stored world-space vertex is also
//! transformed by the emitter's per-step follow delta (see `simulation_space`),
//! so the whole trail stays in the emitter's local frame and moves, orbits and
//! scales with the emitter; `World` trails keep their historical positions.
//!
//! Settings are captured with the particle at birth (like its size and color);
//! `ParticleSystem::set_emitter` only affects particles spawned afterwards.
//! Sub-emitter children use the target emitter's trail settings, because the
//! target emitter is the one that spawns them.
//!
//! [`ParticleSystem::trail_strips`] exposes a render-ready snapshot: one strip
//! per live particle with a trail, oldest/tail vertex first. Widths are logical
//! screen pixels (the same unit the editor and native-player sprite overlays use
//! for `ParticleEmitter3D::size`): the newest head vertex uses `width_start`,
//! the oldest tail vertex uses `width_end`. Vertex colors follow the particle's
//! `color` -> `end_color` transition at the age the vertex was sampled, then
//! alpha is multiplied by the strip fade (`alpha_start` at the head, `alpha_end`
//! at the tail); `width_over_trail`, `color_over_trail`, `size_affects_width`,
//! `size_affects_lifetime` and `inherit_particle_color` modulate that baseline
//! as described in the trail-curves section below. The editor, native player
//! and browser player consume these strips as tapered screen quads painted
//! behind their billboard sprites.
//!
//! With `color_over_lifetime` set, `ParticleSystem::step` writes both `color`
//! and `end_color` to the current gradient sample
//! (`spawn_color * gradient(progress_now)`), so every vertex of the strip gets
//! that same current colour before the strip's own alpha fade; per-vertex
//! gradient sampling is not applied. Emitters without the gradient keep the
//! legacy per-vertex `color -> end_color` interpolation.
//!
//! # Textured trails
//!
//! An optional `texture` (same key validation as particle billboard textures)
//! plus `texture_mode` and `texture_scale` turn each strip into a textured
//! ribbon. `texture_mode: stretch` (the default) maps U from `0` at the oldest
//! tail vertex to `1` at the newest head vertex; `tile` repeats U
//! `texture_scale` times across the strip. Both modes keep V in `0..=1` across
//! the width. Tile segments that cross an integer U boundary are split into
//! interpolated sub-quads so every emitted UV stays inside `0..=1`, which
//! lets the hosts keep their clamped particle texture samplers. The settings
//! are captured with the particle at birth like the rest of the trail config.
//!
//! [`ParticleSystem::trail_texture_settings`] and
//! [`ParticleSystem::trail_texture`] expose the captured texture settings per
//! live particle, [`ParticleSystem::has_textured_trails`] is the host switch
//! for the textured trail path, and
//! [`particle_trail_strip_quads`] is the shared screen-space geometry + UV
//! projection used by the editor, native player and browser player. Untextured
//! strips (`texture: None`) keep the legacy untextured geometry bit-for-bit
//! and report `[0, 0, 1, 1]` UVs.
//!
//! # Trail curves, size scaling and colour inheritance
//!
//! `width_over_trail` and `color_over_trail` reuse the bounded
//! [`ParticleCurve3D`] / [`ParticleGradient3D`] types and validation rules and
//! are evaluated per snapshot vertex at the normalised along-trail position
//! `along = index / (point_count - 1)`: `0` is the oldest tail vertex and `1`
//! the newest head vertex (a single-vertex strip reads as `1`, matching
//! `width_start`). This is the same coordinate the `width_end -> width_start`
//! and `alpha_end -> alpha_start` ramps use; the sampled values are not based
//! on vertex age. Out-of-range, unsorted or non-finite curves deserialise but
//! are rejected by [`ParticleTrail3D::valid`] (and therefore by
//! `ParticleEmitter3D::valid` and `ParticleSystem::build`), exactly like the
//! emitter over-lifetime curves; sampling clamps scalar values to `0..=16`
//! and gradient channels to `0..=1` and is always finite.
//!
//! * `width_over_trail` multiplies the interpolated `width_end -> width_start`
//!   width by `curve(along)`.
//! * `color_over_trail` multiplies all four channels of the vertex colour by
//!   the sampled RGBA after the strip's alpha ramp: the final alpha is
//!   `particle_alpha(progress) * alpha_ramp(along) * gradient_alpha(along)`.
//!   It is a multiplier gradient like `color_over_lifetime`, not an absolute
//!   colour.
//! * `size_affects_width` (default `false`) multiplies the width by the
//!   particle's current `Particle3D::size` — the logical-pixel size after
//!   `size_jitter`, `size_over_lifetime` and `SizeBySpeed`, the same unit as
//!   the widths (a particle size of `1.0` leaves the authored width
//!   unchanged; Unity's `sizeAffectsWidth` semantics). The curved, scaled
//!   width is clamped to `0..=ParticleTrail3D::MAX_EFFECTIVE_WIDTH`.
//! * `size_affects_lifetime` (default `false`) scales the vertex-age cap by
//!   the particle's current size: `effective_lifetime = clamp(lifetime *
//!   particle.size, MIN_LIFETIME, MAX_LIFETIME)`. `TrailState::sample` drops
//!   vertices older than that cap; the newest vertex is always kept.
//! * `inherit_particle_color` (default `true`) keeps the legacy per-vertex
//!   `color -> end_color` interpolation at `progress = point.age /
//!   particle.lifetime`. `false` ignores the particle colour (including any
//!   `color_over_lifetime` result) and starts every vertex at neutral white
//!   `[1, 1, 1, 1]`: only the alpha ramp and `color_over_trail` shape it.
//!
//! With every new field at its default the snapshot arithmetic is the legacy
//! arithmetic bit-for-bit. Texture mapping is unaffected: `texture_mode`,
//! `texture_scale` and the UV geometry depend only on the strip's positions
//! and point count. Unity's `dieWithParticles = false` (trails that outlive
//! their particle) is not modelled: a history lives in the per-particle slot
//! and is always removed together with its particle.
//!
//! # Textured trails

use super::*;
use glam::{Vec2, Vec4};

fn default_trail_lifetime() -> f32 {
    0.5
}
fn default_trail_min_vertex_distance() -> f32 {
    0.05
}
fn default_trail_max_points() -> u8 {
    16
}
fn default_trail_width_start() -> f32 {
    1.0
}
fn default_trail_width_end() -> f32 {
    0.0
}
fn default_trail_alpha_start() -> f32 {
    1.0
}
fn default_trail_alpha_end() -> f32 {
    0.0
}
fn default_trail_texture_scale() -> f32 {
    1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_stretch_trail_texture(mode: &ParticleTrailTextureMode) -> bool {
    *mode == ParticleTrailTextureMode::Stretch
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_trail_texture_scale(value: &f32) -> bool {
    *value == 1.0
}

/// How a textured trail maps the texture's U coordinate along the strip.
///
/// V always spans `0..=1` across the ribbon width. Only meaningful when the
/// trail config carries a `texture`; untextured trails emit `[0, 0, 1, 1]`
/// UVs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleTrailTextureMode {
    /// One texture copy spans the whole strip: U runs from `0` at the oldest
    /// tail vertex to `1` at the newest head vertex.
    #[default]
    Stretch,
    /// The texture repeats across the strip: U advances linearly with the
    /// normalised along-strip vertex position and `texture_scale` copies fit
    /// across the whole strip. Segments that cross a tile boundary are split
    /// into interpolated sub-quads so every emitted UV stays inside `0..=1`.
    Tile,
}

/// Per-strip trail texture settings for one live particle.
///
/// Returned by [`ParticleSystem::trail_texture_settings`] from the trail
/// settings captured when the particle was born. `texture` is the logical
/// asset key (validated like a particle billboard texture key); hosts resolve
/// it through their particle texture cache and keep the white fallback when
/// the asset is missing or undecodable. `scale` only affects
/// [`ParticleTrailTextureMode::Tile`].
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleTrailTexture3D {
    /// Logical project asset key / path of the ribbon texture.
    pub texture: String,
    /// How U advances along the strip.
    pub mode: ParticleTrailTextureMode,
    /// Number of U repeats across the whole strip (`0.01..=100`, default `1.0`).
    pub scale: f32,
}

/// One projected trail ribbon segment ready for a host sprite batch.
///
/// The quad is a logical-pixel rectangle (top-left origin) rotated
/// counter-clockwise about its centre; it carries the averaged endpoint
/// colour and its per-segment texture UV rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleTrailQuad3D {
    /// Average `ndc.z` of the segment endpoints (farther is larger).
    pub depth: f32,
    /// Logical pixels `[x, y, width, height]`, top-left origin, unrotated.
    pub rect: [f32; 4],
    /// Average endpoint RGBA.
    pub color: [f32; 4],
    /// Counter-clockwise rotation in radians (clip-space y-up convention).
    pub rotation: f32,
    /// `[u_min, v_min, u_max, v_max]`; `[0, 0, 1, 1]` when untextured.
    pub uv: [f32; 4],
}

/// Unity `TrailModule`-like ribbon settings for one emitter.
///
/// Every particle spawned with an enabled trail owns a bounded history of
/// recent world-space positions (at most `max_points` vertices, spaced by at
/// least `min_vertex_distance`, each kept for at most `lifetime` seconds of
/// particle age). Trails disappear with their particle and freeze while the
/// system is paused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleTrail3D {
    /// Whether particles born from this emitter record a trail.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Maximum vertex age in seconds, in particle age (`0.01..=60`).
    #[serde(default = "default_trail_lifetime")]
    pub lifetime: f32,
    /// Minimum world-space distance between consecutive recorded vertices.
    #[serde(default = "default_trail_min_vertex_distance")]
    pub min_vertex_distance: f32,
    /// Maximum vertices per strip, in `2..=64`.
    #[serde(default = "default_trail_max_points")]
    pub max_points: u8,
    /// Ribbon width in logical pixels at the newest (head) vertex.
    #[serde(default = "default_trail_width_start")]
    pub width_start: f32,
    /// Ribbon width in logical pixels at the oldest (tail) vertex.
    #[serde(default = "default_trail_width_end")]
    pub width_end: f32,
    /// Alpha multiplier at the newest (head) vertex.
    #[serde(default = "default_trail_alpha_start")]
    pub alpha_start: f32,
    /// Alpha multiplier at the oldest (tail) vertex.
    #[serde(default = "default_trail_alpha_end")]
    pub alpha_end: f32,
    /// Optional scalar multiplier curve evaluated at the normalised along-trail
    /// position (`0` = oldest tail vertex, `1` = newest head vertex, the same
    /// coordinate as `width_end -> width_start`). The sampled value (`0..=16`)
    /// multiplies the interpolated width. Validated like the emitter curves
    /// ([`ParticleCurve3D::valid`]); for a valid curve the key range clamps and
    /// values between keys interpolate linearly. Absent keeps the legacy
    /// linear taper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_over_trail: Option<ParticleCurve3D>,
    /// Optional RGBA multiplier gradient evaluated at the normalised along-trail
    /// position (`0` = oldest tail, `1` = newest head). The sampled RGBA
    /// multiplies the per-vertex colour after the `alpha_end -> alpha_start`
    /// ramp, so the final alpha is `particle_alpha(progress) * alpha_ramp *
    /// gradient_alpha(along)` (`alpha_ramp * gradient_alpha` when
    /// `inherit_particle_color` is `false`). Validated like the emitter
    /// gradients ([`ParticleGradient3D::valid`]). Absent keeps the legacy
    /// colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_over_trail: Option<ParticleGradient3D>,
    /// Multiply the ribbon width by the particle's current logical-pixel size
    /// (after `size_jitter`, `size_over_lifetime` and `SizeBySpeed`, the same
    /// unit as the widths). A particle size of `1.0` leaves the authored width
    /// unchanged; with the default particle size `2.0` the widths double. The
    /// result is still multiplied by `width_over_trail` (when set) and clamped
    /// to `0..=ParticleTrail3D::MAX_EFFECTIVE_WIDTH`. Default `false` keeps the
    /// legacy authored width.
    #[serde(default, skip_serializing_if = "is_false")]
    pub size_affects_width: bool,
    /// Scale the vertex-lifetime cap (`lifetime`) by the particle's current
    /// size: `effective_lifetime = clamp(lifetime * particle.size,
    /// MIN_LIFETIME, MAX_LIFETIME)` seconds. Default `false` keeps `lifetime`
    /// unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub size_affects_lifetime: bool,
    /// Whether the trail inherits the particle's per-vertex colour. `true`
    /// (default) keeps the legacy `color -> end_color` interpolation at the
    /// sampled age. `false` ignores the particle colour (and any
    /// `color_over_lifetime` result) and uses neutral white `[1, 1, 1, 1]`, so
    /// only `alpha_start..alpha_end` and `color_over_trail` shape the vertex.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub inherit_particle_color: bool,
    /// Optional logical project asset key / path of the ribbon texture.
    /// Non-empty, at most [`MAX_PARTICLE_TEXTURE_KEY_BYTES`] UTF-8 bytes and
    /// free of control characters (the same constraints as
    /// `ParticleEmitter3D::texture`). Absent keeps the legacy untextured
    /// ribbon; hosts fall back to white when the key cannot be resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    /// How the texture's U coordinate maps along the strip. `stretch`
    /// (default) spans `0..=1` across the whole strip; `tile` repeats U
    /// `texture_scale` times. Ignored without `texture`.
    #[serde(default, skip_serializing_if = "is_stretch_trail_texture")]
    pub texture_mode: ParticleTrailTextureMode,
    /// Number of U repeats across the whole strip in `tile` mode
    /// (`0.01..=100`, default `1.0`). Ignored in `stretch` mode.
    #[serde(
        default = "default_trail_texture_scale",
        skip_serializing_if = "is_default_trail_texture_scale"
    )]
    pub texture_scale: f32,
}

impl Default for ParticleTrail3D {
    fn default() -> Self {
        Self {
            enabled: true,
            lifetime: default_trail_lifetime(),
            min_vertex_distance: default_trail_min_vertex_distance(),
            max_points: default_trail_max_points(),
            width_start: default_trail_width_start(),
            width_end: default_trail_width_end(),
            alpha_start: default_trail_alpha_start(),
            alpha_end: default_trail_alpha_end(),
            width_over_trail: None,
            color_over_trail: None,
            size_affects_width: false,
            size_affects_lifetime: false,
            inherit_particle_color: true,
            texture: None,
            texture_mode: ParticleTrailTextureMode::Stretch,
            texture_scale: default_trail_texture_scale(),
        }
    }
}

impl ParticleTrail3D {
    /// Smallest accepted strip vertex cap.
    pub const MIN_POINTS: u8 = 2;
    /// Largest accepted strip vertex cap.
    pub const MAX_POINTS: u8 = 64;
    /// Smallest accepted vertex lifetime in seconds.
    pub const MIN_LIFETIME: f32 = 0.01;
    /// Largest accepted vertex lifetime in seconds.
    pub const MAX_LIFETIME: f32 = 60.0;
    /// Largest accepted minimum vertex distance in world units.
    pub const MAX_VERTEX_DISTANCE: f32 = 1_000.0;
    /// Largest accepted ribbon width in logical pixels.
    pub const MAX_WIDTH: f32 = 64.0;
    /// Largest effective ribbon width in logical pixels after `width_over_trail`
    /// and `size_affects_width` scaling; snapshot widths are clamped to this.
    pub const MAX_EFFECTIVE_WIDTH: f32 = 1024.0;
    /// Smallest accepted `texture_scale`.
    pub const MIN_TEXTURE_SCALE: f32 = 0.01;
    /// Largest accepted `texture_scale`.
    pub const MAX_TEXTURE_SCALE: f32 = 100.0;

    #[must_use]
    pub fn valid(&self) -> bool {
        self.lifetime.is_finite()
            && (Self::MIN_LIFETIME..=Self::MAX_LIFETIME).contains(&self.lifetime)
            && self.min_vertex_distance.is_finite()
            && (0.0..=Self::MAX_VERTEX_DISTANCE).contains(&self.min_vertex_distance)
            && (Self::MIN_POINTS..=Self::MAX_POINTS).contains(&self.max_points)
            && self.width_start.is_finite()
            && (0.0..=Self::MAX_WIDTH).contains(&self.width_start)
            && self.width_end.is_finite()
            && (0.0..=Self::MAX_WIDTH).contains(&self.width_end)
            && self.alpha_start.is_finite()
            && (0.0..=1.0).contains(&self.alpha_start)
            && self.alpha_end.is_finite()
            && (0.0..=1.0).contains(&self.alpha_end)
            && self
                .width_over_trail
                .as_ref()
                .is_none_or(ParticleCurve3D::valid)
            && self
                .color_over_trail
                .as_ref()
                .is_none_or(ParticleGradient3D::valid)
            && self
                .texture
                .as_deref()
                .is_none_or(valid_particle_texture_key)
            && self.texture_scale.is_finite()
            && (Self::MIN_TEXTURE_SCALE..=Self::MAX_TEXTURE_SCALE).contains(&self.texture_scale)
    }
}

/// One render-ready trail vertex in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleTrailVertex3D {
    /// World-space position sampled during simulation.
    pub position: [f32; 3],
    /// RGBA at the sampled particle age, including the strip alpha ramp,
    /// `color_over_trail` and `inherit_particle_color` (defaults: inherited
    /// `color -> end_color`, alpha ramp only).
    pub color: [f32; 4],
    /// Ribbon width in logical pixels at this vertex after the optional
    /// `width_over_trail` and `size_affects_width` multipliers (clamped to
    /// [`ParticleTrail3D::MAX_EFFECTIVE_WIDTH`]).
    pub width: f32,
}

/// A trailing particle's snapshot strip, oldest tail vertex first.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleTrailStrip3D {
    /// Index into [`ParticleSystem::particles`] for the owning live particle.
    pub particle_index: usize,
    /// Strip vertices from the oldest tail to the newest head vertex.
    pub points: Vec<ParticleTrailVertex3D>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TrailPoint {
    position: [f32; 3],
    age: f32,
}

/// Bounded world-space trail history kept in parallel with one live particle.
#[derive(Debug)]
pub(super) struct TrailState {
    config: ParticleTrail3D,
    points: Vec<TrailPoint>,
}

impl TrailState {
    pub(super) fn new(config: ParticleTrail3D, position: [f32; 3]) -> Self {
        Self {
            config,
            points: vec![TrailPoint { position, age: 0.0 }],
        }
    }

    /// Applies the emitter's `Local` simulation-space follow delta to every
    /// stored world-space vertex. Non-finite results are skipped so a
    /// degenerate transform cannot poison the history.
    pub(super) fn transform(&mut self, delta: Mat4) {
        for point in &mut self.points {
            let position = delta.transform_point3(Vec3::from_array(point.position));
            if position.is_finite() {
                point.position = position.to_array();
            }
        }
    }

    /// Appends a vertex when the particle moved far enough, then enforces the
    /// lifetime and `max_points` caps. Always retains the newest vertex so the
    /// next sample is measured from the last recorded world position.
    pub(super) fn sample(&mut self, position: [f32; 3], age: f32, particle_size: f32) {
        let distance_squared = self.points.last().map_or(f32::INFINITY, |last| {
            Vec3::from_array(last.position).distance_squared(Vec3::from_array(position))
        });
        let threshold = self.config.min_vertex_distance * self.config.min_vertex_distance;
        if distance_squared > 0.0 && distance_squared >= threshold {
            self.points.push(TrailPoint { position, age });
        }
        let cutoff = age - self.effective_lifetime(particle_size);
        let keep_from = self.points.len().saturating_sub(1);
        let expired = self
            .points
            .iter()
            .take_while(|point| point.age < cutoff)
            .count()
            .min(keep_from);
        if expired > 0 {
            self.points.drain(..expired);
        }
        let max = usize::from(self.config.max_points);
        if self.points.len() > max {
            let drop = self.points.len() - max;
            self.points.drain(..drop);
        }
    }

    /// Vertex-age cap for the current particle size. `size_affects_lifetime`
    /// scales `lifetime` by the particle's size and clamps the result to the
    /// authored lifetime bounds so a degenerate size cannot make the history
    /// unbounded.
    fn effective_lifetime(&self, particle_size: f32) -> f32 {
        if !self.config.size_affects_lifetime {
            return self.config.lifetime;
        }
        let scaled = self.config.lifetime * particle_size;
        if scaled.is_finite() {
            scaled.clamp(ParticleTrail3D::MIN_LIFETIME, ParticleTrail3D::MAX_LIFETIME)
        } else {
            self.config.lifetime
        }
    }

    pub(super) fn snapshot(
        &self,
        particle_index: usize,
        particle: &Particle3D,
    ) -> ParticleTrailStrip3D {
        let span = self.points.len().saturating_sub(1).max(1) as f32;
        let mut points = Vec::with_capacity(self.points.len());
        for (index, point) in self.points.iter().enumerate() {
            let along = if self.points.len() > 1 {
                index as f32 / span
            } else {
                1.0
            };
            let progress = if particle.lifetime > 0.0 {
                (point.age / particle.lifetime).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut color = if self.config.inherit_particle_color {
                let mut color = [0.0; 4];
                for (channel, value) in color.iter_mut().enumerate() {
                    *value = particle.color[channel]
                        + (particle.end_color[channel] - particle.color[channel]) * progress;
                }
                color
            } else {
                [1.0; 4]
            };
            color[3] *=
                self.config.alpha_end + (self.config.alpha_start - self.config.alpha_end) * along;
            if let Some(gradient) = &self.config.color_over_trail {
                let tint = gradient.sample(along);
                for (channel, value) in color.iter_mut().enumerate() {
                    *value *= tint[channel];
                }
            }
            let mut width =
                self.config.width_end + (self.config.width_start - self.config.width_end) * along;
            if let Some(curve) = &self.config.width_over_trail {
                width *= curve.sample(along);
            }
            if self.config.size_affects_width {
                width *= particle.size;
            }
            let width = if width.is_finite() {
                width.clamp(0.0, ParticleTrail3D::MAX_EFFECTIVE_WIDTH)
            } else {
                0.0
            };
            points.push(ParticleTrailVertex3D {
                position: point.position,
                color,
                width,
            });
        }
        ParticleTrailStrip3D {
            particle_index,
            points,
        }
    }

    /// Logical ribbon texture key captured when the particle was born.
    pub(super) fn texture(&self) -> Option<&str> {
        self.config.texture.as_deref()
    }

    /// Captured ribbon texture settings for this trail, if it has a texture.
    pub(super) fn texture_settings(&self) -> Option<ParticleTrailTexture3D> {
        Some(ParticleTrailTexture3D {
            texture: self.config.texture.clone()?,
            mode: self.config.texture_mode,
            scale: self.config.texture_scale,
        })
    }
}

/// Upper bound on tile-boundary splits per ribbon segment. A validated
/// `texture_scale` is at most 100, so at most 101 tile boundaries can fall in
/// one segment; the extra room covers rounding and keeps a hand-built
/// settings value from emitting unbounded geometry.
const MAX_TRAIL_TILE_SPLITS: usize = 128;

/// Projects one trail vertex to logical screen pixels (top-left origin) and its
/// clip depth. Points behind the camera or outside the clip volume are culled,
/// exactly like the host billboard projections.
fn project_trail_point(
    point: [f32; 3],
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(Vec2, f32)> {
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

/// Projects one trail strip into logical-pixel ribbon quads, oldest tail
/// segment first.
///
/// Each consecutive pair of strip vertices becomes one oriented, tapered quad
/// using the average endpoint width, colour and depth. Segments with an
/// off-screen/behind-camera endpoint, zero length or zero width are culled.
///
/// With `texture: None` this is exactly the legacy untextured trail geometry:
/// one quad per segment and `[0, 0, 1, 1]` UVs. With `Some(settings)` the U
/// span follows [`ParticleTrailTextureMode`]: `stretch` shares one `0..=1`
/// span across the whole strip (segment `i` of `n` gets `i/n .. (i+1)/n`);
/// `tile` advances U linearly with the normalised along-strip position,
/// repeats `scale` times across the strip and splits any segment crossing a
/// tile boundary into interpolated sub-quads with UVs inside `0..=1`.
///
/// The hosts' sprite batches provide the painter order: trail quads are
/// depth-sorted far-to-near and drawn before every billboard.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one projection loop covers the legacy, stretch and tile UV paths without duplicating the shared geometry"
)]
pub fn particle_trail_strip_quads(
    strip: &ParticleTrailStrip3D,
    texture: Option<&ParticleTrailTexture3D>,
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<ParticleTrailQuad3D> {
    let point_count = strip.points.len();
    if point_count < 2 {
        return Vec::new();
    }
    let segment_count = point_count - 1;
    let projected: Vec<Option<(Vec2, f32)>> = strip
        .points
        .iter()
        .map(|point| project_trail_point(point.position, view_projection, viewport))
        .collect();
    let mut quads = Vec::new();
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
        let depth = (tail.1 + head.1) * 0.5;
        let rotation = (-delta.y).atan2(delta.x);
        let legacy = ParticleTrailQuad3D {
            depth,
            rect: [
                center.x - length * 0.5,
                center.y - width * 0.5,
                length,
                width,
            ],
            color,
            rotation,
            uv: [0.0, 0.0, 1.0, 1.0],
        };
        let Some(texture) = texture else {
            quads.push(legacy);
            continue;
        };
        let start = index as f32 / segment_count as f32;
        let end = (index + 1) as f32 / segment_count as f32;
        match texture.mode {
            ParticleTrailTextureMode::Stretch => {
                quads.push(ParticleTrailQuad3D {
                    uv: [start, 0.0, end, 1.0],
                    ..legacy
                });
            }
            ParticleTrailTextureMode::Tile => {
                let scale = if texture.scale.is_finite() {
                    texture.scale.clamp(
                        ParticleTrail3D::MIN_TEXTURE_SCALE,
                        ParticleTrail3D::MAX_TEXTURE_SCALE,
                    )
                } else {
                    1.0
                };
                let u0 = start * scale;
                let u1 = end * scale;
                let span = u1 - u0;
                if span <= 0.0 {
                    quads.push(legacy);
                    continue;
                }
                let mut u = u0;
                let mut guard = 0usize;
                while u < u1 && guard < MAX_TRAIL_TILE_SPLITS {
                    let tile = u.floor();
                    let next = (tile + 1.0).min(u1);
                    let ta = ((u - u0) / span).clamp(0.0, 1.0);
                    let tb = ((next - u0) / span).clamp(0.0, 1.0);
                    if tb <= ta {
                        break;
                    }
                    let mid = (ta + tb) * 0.5;
                    let sub_center = tail.0 + delta * mid;
                    let sub_length = length * (tb - ta);
                    let sub_width = pair[0].width + (pair[1].width - pair[0].width) * mid;
                    let mut sub_color = [0.0; 4];
                    for (channel, value) in sub_color.iter_mut().enumerate() {
                        *value = pair[0].color[channel]
                            + (pair[1].color[channel] - pair[0].color[channel]) * mid;
                    }
                    quads.push(ParticleTrailQuad3D {
                        depth: tail.1 + (head.1 - tail.1) * mid,
                        rect: [
                            sub_center.x - sub_length * 0.5,
                            sub_center.y - sub_width * 0.5,
                            sub_length,
                            sub_width,
                        ],
                        color: sub_color,
                        rotation,
                        uv: [u - tile, 0.0, next - tile, 1.0],
                    });
                    u = next;
                    guard += 1;
                }
            }
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_config_defaults_validate_and_serialize_compactly() {
        let trail = ParticleTrail3D::default();
        assert!(trail.valid());
        assert_eq!(trail.max_points, 16);
        assert!(trail.enabled);
        assert_eq!(trail.texture, None);
        assert_eq!(trail.texture_mode, ParticleTrailTextureMode::Stretch);
        assert_eq!(trail.texture_scale, 1.0);
        let json = serde_json::to_value(&trail).unwrap();
        assert!((json["min_vertex_distance"].as_f64().unwrap() - 0.05).abs() < 1.0e-6);
        assert!(json.get("texture").is_none());
        assert!(json.get("texture_mode").is_none());
        assert!(json.get("texture_scale").is_none());
        // Every field is serde-defaulted, so an empty object is a valid trail.
        assert_eq!(
            serde_json::from_value::<ParticleTrail3D>(json.clone()).unwrap(),
            trail
        );
        let empty = serde_json::from_str::<ParticleTrail3D>("{}").unwrap();
        assert_eq!(empty, trail);
        assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"unknown":1}"#).is_err());
        // TrailModule parity fields default to the legacy behaviour and are
        // omitted from serialisation while they hold those defaults.
        assert_eq!(trail.width_over_trail, None);
        assert_eq!(trail.color_over_trail, None);
        assert!(!trail.size_affects_width);
        assert!(!trail.size_affects_lifetime);
        assert!(trail.inherit_particle_color);
        for key in [
            "width_over_trail",
            "color_over_trail",
            "size_affects_width",
            "size_affects_lifetime",
            "inherit_particle_color",
        ] {
            assert!(json.get(key).is_none(), "default trail omits {key}");
        }

        // The parity fields are serde-defaulted and roundtrip when set.
        let parity: ParticleTrail3D = serde_json::from_str(
            r#"{
                "width_over_trail":{"keys":[{"time":0.0,"value":0.5},{"time":1.0,"value":2.0}]},
                "color_over_trail":{"constant":[1.0,0.5,0.25,0.75]},
                "size_affects_width":true,
                "size_affects_lifetime":true,
                "inherit_particle_color":false
            }"#,
        )
        .unwrap();
        assert!(parity.valid());
        assert_eq!(parity.width_over_trail.as_ref().unwrap().sample(0.0), 0.5);
        assert_eq!(
            parity.color_over_trail.as_ref().unwrap().sample(0.5),
            [1.0, 0.5, 0.25, 0.75]
        );
        let json = serde_json::to_value(&parity).unwrap();
        assert_eq!(json["size_affects_width"], true);
        assert_eq!(json["size_affects_lifetime"], true);
        assert_eq!(json["inherit_particle_color"], false);
        assert_eq!(json["width_over_trail"]["keys"][1]["value"], 2.0);
        assert_eq!(
            serde_json::from_value::<ParticleTrail3D>(json).unwrap(),
            parity
        );

        // Trail texture fields are serde-defaulted and serialize when set.
        let textured: ParticleTrail3D = serde_json::from_str(
            r#"{"texture":"fx/ribbon","texture_mode":"tile","texture_scale":2.5}"#,
        )
        .unwrap();
        assert_eq!(textured.texture.as_deref(), Some("fx/ribbon"));
        assert_eq!(textured.texture_mode, ParticleTrailTextureMode::Tile);
        assert_eq!(textured.texture_scale, 2.5);
        assert!(textured.valid());
        let json = serde_json::to_value(&textured).unwrap();
        assert_eq!(json["texture"], "fx/ribbon");
        assert_eq!(json["texture_mode"], "tile");
        assert_eq!(json["texture_scale"], 2.5);
        let round_trip: ParticleTrail3D = serde_json::from_value(json).unwrap();
        assert_eq!(round_trip, textured);
        assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"texture_mode":"wrap"}"#).is_err());
        assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"texture":7}"#).is_err());
    }

    #[test]
    fn trail_config_rejects_out_of_range_or_nonfinite_values() {
        let mut trail = ParticleTrail3D::default();
        for invalid in [
            ParticleTrail3D {
                lifetime: 0.0,
                ..trail.clone()
            },
            ParticleTrail3D {
                lifetime: 60.1,
                ..trail.clone()
            },
            ParticleTrail3D {
                lifetime: f32::NAN,
                ..trail.clone()
            },
            ParticleTrail3D {
                min_vertex_distance: -0.1,
                ..trail.clone()
            },
            ParticleTrail3D {
                min_vertex_distance: f32::INFINITY,
                ..trail.clone()
            },
            ParticleTrail3D {
                max_points: 1,
                ..trail.clone()
            },
            ParticleTrail3D {
                max_points: 65,
                ..trail.clone()
            },
            ParticleTrail3D {
                width_start: -1.0,
                ..trail.clone()
            },
            ParticleTrail3D {
                width_end: 64.5,
                ..trail.clone()
            },
            ParticleTrail3D {
                alpha_start: 1.1,
                ..trail.clone()
            },
            ParticleTrail3D {
                alpha_end: f32::NAN,
                ..trail.clone()
            },
            ParticleTrail3D {
                texture: Some(String::new()),
                ..trail.clone()
            },
            ParticleTrail3D {
                texture: Some("x".repeat(MAX_PARTICLE_TEXTURE_KEY_BYTES + 1)),
                ..trail.clone()
            },
            ParticleTrail3D {
                texture: Some("fx/\nribbon".into()),
                ..trail.clone()
            },
            ParticleTrail3D {
                texture_scale: 0.0,
                ..trail.clone()
            },
            ParticleTrail3D {
                texture_scale: 100.1,
                ..trail.clone()
            },
            ParticleTrail3D {
                texture_scale: f32::NAN,
                ..trail.clone()
            },
            ParticleTrail3D {
                texture_scale: f32::INFINITY,
                ..trail.clone()
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
        // Bounds are inclusive and a disabled trail still validates its fields.
        trail.lifetime = ParticleTrail3D::MAX_LIFETIME;
        trail.min_vertex_distance = 0.0;
        trail.max_points = ParticleTrail3D::MAX_POINTS;
        trail.width_start = ParticleTrail3D::MAX_WIDTH;
        trail.width_end = 0.0;
        trail.alpha_start = 0.0;
        trail.alpha_end = 1.0;
        trail.texture = Some("x".repeat(MAX_PARTICLE_TEXTURE_KEY_BYTES));
        trail.texture_mode = ParticleTrailTextureMode::Tile;
        trail.texture_scale = ParticleTrail3D::MIN_TEXTURE_SCALE;
        assert!(trail.valid());
        trail.texture_scale = ParticleTrail3D::MAX_TEXTURE_SCALE;
        assert!(trail.valid());
        trail.enabled = false;
        assert!(trail.valid());
    }

    #[test]
    fn trail_curve_and_gradient_fields_validate_like_the_emitter_curves() {
        let trail = ParticleTrail3D::default();
        for invalid in [
            ParticleTrail3D {
                width_over_trail: Some(ParticleCurve3D::from_keys(vec![
                    ParticleCurveKey3D {
                        time: 0.0,
                        value: 1.0,
                    },
                    ParticleCurveKey3D {
                        time: 0.0,
                        value: 2.0,
                    },
                ])),
                ..trail.clone()
            },
            ParticleTrail3D {
                width_over_trail: Some(ParticleCurve3D::constant(-0.1)),
                ..trail.clone()
            },
            ParticleTrail3D {
                width_over_trail: Some(ParticleCurve3D::constant(16.1)),
                ..trail.clone()
            },
            ParticleTrail3D {
                width_over_trail: Some(ParticleCurve3D::constant(f32::NAN)),
                ..trail.clone()
            },
            ParticleTrail3D {
                width_over_trail: Some(ParticleCurve3D::from_keys(
                    (0..=16)
                        .map(|index| ParticleCurveKey3D {
                            time: index as f32 / 16.0,
                            value: 1.0,
                        })
                        .collect(),
                )),
                ..trail.clone()
            },
            ParticleTrail3D {
                color_over_trail: Some(ParticleGradient3D::constant([1.0, 1.0, 1.0, 1.1])),
                ..trail.clone()
            },
            ParticleTrail3D {
                color_over_trail: Some(ParticleGradient3D::constant([f32::NAN, 1.0, 1.0, 1.0])),
                ..trail.clone()
            },
            ParticleTrail3D {
                color_over_trail: Some(ParticleGradient3D::from_keys(vec![
                    ParticleGradientKey3D {
                        time: 0.5,
                        color: [1.0; 4],
                    },
                    ParticleGradientKey3D {
                        time: 0.25,
                        color: [1.0; 4],
                    },
                ])),
                ..trail.clone()
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
        // The same bounds as the emitter curves are inclusive; the booleans
        // accept either value and do not affect validity.
        let mut trail = trail;
        trail.width_over_trail = Some(ParticleCurve3D::constant(ParticleCurve3D::MAX_VALUE));
        trail.color_over_trail = Some(ParticleGradient3D::constant([0.0, 0.5, 1.0, 1.0]));
        assert!(trail.valid());
        trail.width_over_trail = Some(ParticleCurve3D::constant(ParticleCurve3D::MIN_VALUE));
        trail.color_over_trail = Some(ParticleGradient3D::constant([0.0; 4]));
        assert!(trail.valid());
        trail.size_affects_width = true;
        trail.size_affects_lifetime = true;
        trail.inherit_particle_color = false;
        assert!(trail.valid());
        trail.size_affects_width = false;
        trail.size_affects_lifetime = false;
        trail.inherit_particle_color = true;
        assert!(trail.valid());
    }

    #[test]
    fn trail_sampling_enforces_distance_cap_and_lifetime() {
        let mut state = TrailState::new(
            ParticleTrail3D {
                lifetime: 10.0,
                min_vertex_distance: 1.0,
                max_points: 3,
                ..ParticleTrail3D::default()
            },
            [0.0; 3],
        );
        state.sample([0.5, 0.0, 0.0], 0.1, 1.0);
        assert_eq!(state.points.len(), 1, "below min_vertex_distance");
        state.sample([1.0, 0.0, 0.0], 0.2, 1.0);
        assert_eq!(state.points.len(), 2);
        state.sample([2.0, 0.0, 0.0], 0.3, 1.0);
        state.sample([3.0, 0.0, 0.0], 0.4, 1.0);
        assert_eq!(state.points.len(), 3, "max_points caps the strip");
        assert_eq!(state.points[0].position, [1.0, 0.0, 0.0]);
        state.sample([3.0, 0.0, 0.0], 0.5, 1.0);
        assert_eq!(
            state.points.len(),
            3,
            "no duplicate vertex without movement"
        );

        let mut short = TrailState::new(
            ParticleTrail3D {
                lifetime: 0.5,
                min_vertex_distance: 0.0,
                max_points: 8,
                ..ParticleTrail3D::default()
            },
            [0.0; 3],
        );
        short.sample([1.0, 0.0, 0.0], 0.2, 1.0);
        short.sample([2.0, 0.0, 0.0], 0.4, 1.0);
        assert_eq!(short.points.len(), 3);
        short.sample([2.0, 0.0, 0.0], 0.6, 1.0);
        assert_eq!(short.points.len(), 2, "vertices older than lifetime expire");
        assert_eq!(short.points[0].position, [1.0, 0.0, 0.0]);
        short.sample([2.0, 0.0, 0.0], 2.0, 1.0);
        assert_eq!(short.points.len(), 1, "the newest vertex is always kept");
    }

    fn trail_vertex(x: f32, width: f32) -> ParticleTrailVertex3D {
        ParticleTrailVertex3D {
            position: [x, 0.0, 0.5],
            color: [1.0, 0.0, 0.0, 1.0],
            width,
        }
    }

    fn trail_strip(xs: &[f32]) -> ParticleTrailStrip3D {
        ParticleTrailStrip3D {
            particle_index: 7,
            points: xs.iter().map(|x| trail_vertex(*x, 4.0)).collect(),
        }
    }

    fn trail_texture(mode: ParticleTrailTextureMode, scale: f32) -> ParticleTrailTexture3D {
        ParticleTrailTexture3D {
            texture: "fx/ribbon".into(),
            mode,
            scale,
        }
    }

    #[test]
    fn untextured_trail_strip_quads_keep_legacy_geometry_and_full_uvs() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = ParticleTrailStrip3D {
            particle_index: 4,
            points: vec![
                trail_vertex(-0.5, 2.0),
                trail_vertex(0.0, 4.0),
                trail_vertex(0.5, 2.0),
            ],
        };
        let quads = particle_trail_strip_quads(&strip, None, Mat4::IDENTITY, viewport);
        assert_eq!(quads.len(), 2);
        // Screen points 25 -> 50 -> 75 at y 50, equal endpoint depths 0.5.
        let first = quads[0];
        assert_eq!(first.depth, 0.5);
        assert_eq!(first.rect, [25.0, 48.5, 25.0, 3.0]);
        assert_eq!(first.color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(first.rotation, 0.0);
        assert_eq!(first.uv, [0.0, 0.0, 1.0, 1.0]);
        let second = quads[1];
        assert_eq!(second.rect, [50.0, 48.5, 25.0, 3.0]);
        assert_eq!(second.uv, [0.0, 0.0, 1.0, 1.0]);
        // The shared projection is a pure function of the strip.
        assert_eq!(
            quads,
            particle_trail_strip_quads(&strip, None, Mat4::IDENTITY, viewport)
        );
    }

    #[test]
    fn stretch_trail_texture_spans_u_across_the_whole_strip() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = trail_strip(&[-0.5, 0.0, 0.5]);
        let untextured = particle_trail_strip_quads(&strip, None, Mat4::IDENTITY, viewport);
        let texture = trail_texture(ParticleTrailTextureMode::Stretch, 5.0);
        let quads = particle_trail_strip_quads(&strip, Some(&texture), Mat4::IDENTITY, viewport);
        assert_eq!(quads.len(), 2);
        // Stretch ignores texture_scale: two segments share one 0..=1 span.
        assert_eq!(quads[0].uv, [0.0, 0.0, 0.5, 1.0]);
        assert_eq!(quads[1].uv, [0.5, 0.0, 1.0, 1.0]);
        // Geometry (widths, taper, colours, depth, rotation) is unchanged.
        for (textured, plain) in quads.iter().zip(&untextured) {
            assert_eq!(textured.rect, plain.rect);
            assert_eq!(textured.color, plain.color);
            assert_eq!(textured.depth, plain.depth);
            assert_eq!(textured.rotation, plain.rotation);
        }
    }

    #[test]
    fn tile_trail_texture_repeats_across_the_strip_and_splits_at_tile_boundaries() {
        let viewport = Vec2::new(100.0, 100.0);
        // Screen points 25 -> 37.5 -> 50 -> 62.5 (three 12.5 px segments).
        let strip = trail_strip(&[-0.5, -0.25, 0.0, 0.25]);
        let texture = trail_texture(ParticleTrailTextureMode::Tile, 2.0);
        let quads = particle_trail_strip_quads(&strip, Some(&texture), Mat4::IDENTITY, viewport);
        // U runs 0 -> 2 across the strip: segment 0 is inside tile 0, segment 1
        // crosses U=1 and splits in half, segment 2 is inside tile 1.
        assert_eq!(quads.len(), 4);
        let close = |actual: f32, expected: f32| (actual - expected).abs() < 1.0e-6;
        assert!(close(quads[0].uv[2], 2.0 / 3.0), "{:?}", quads[0].uv);
        assert!((quads[1].uv[0] - 2.0 / 3.0).abs() < 1.0e-6);
        assert_eq!(quads[1].uv[2], 1.0);
        assert_eq!(quads[1].uv[1], 0.0);
        assert_eq!(quads[1].uv[3], 1.0);
        assert_eq!(quads[2].uv[0], 0.0);
        assert!(close(quads[2].uv[2], 1.0 / 3.0), "{:?}", quads[2].uv);
        assert!((quads[3].uv[0] - 1.0 / 3.0).abs() < 1.0e-6);
        assert_eq!(quads[3].uv[2], 1.0);
        for quad in &quads {
            assert!(quad.uv[0] >= 0.0 && quad.uv[2] <= 1.0, "{:?}", quad.uv);
            assert_eq!(quad.uv[1], 0.0);
            assert_eq!(quad.uv[3], 1.0);
        }
        // The split segment's halves tile the original 12.5 px span exactly.
        assert!((quads[1].rect[2] - 6.25).abs() < 1.0e-5);
        assert!((quads[2].rect[2] - 6.25).abs() < 1.0e-5);
        assert!((quads[1].rect[0] - 37.5).abs() < 1.0e-5);
        assert!((quads[2].rect[0] - 43.75).abs() < 1.0e-5);
        assert_eq!(quads[0].rect[2], 12.5);
        assert_eq!(quads[3].rect[2], 12.5);
    }

    #[test]
    fn tile_splitting_interpolates_width_colour_and_handles_multiple_boundaries() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                ParticleTrailVertex3D {
                    position: [-0.5, 0.0, 0.5],
                    color: [1.0, 0.0, 0.0, 1.0],
                    width: 2.0,
                },
                ParticleTrailVertex3D {
                    position: [0.5, 0.0, 0.5],
                    color: [0.0, 0.0, 1.0, 0.0],
                    width: 6.0,
                },
            ],
        };
        // One 50 px segment; U 0 -> 2.5 splits at 1, 2 into 40%, 40%, 20%.
        let texture = trail_texture(ParticleTrailTextureMode::Tile, 2.5);
        let quads = particle_trail_strip_quads(&strip, Some(&texture), Mat4::IDENTITY, viewport);
        assert_eq!(quads.len(), 3);
        assert_eq!(quads[0].uv, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(quads[1].uv, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(quads[2].uv, [0.0, 0.0, 0.5, 1.0]);
        // Width and colour interpolate at each sub-quad's midpoint t (0.2/0.6/0.9).
        for (quad, (length, width, red, blue, alpha)) in quads.iter().zip([
            (20.0, 2.8, 0.8, 0.2, 0.8),
            (20.0, 4.4, 0.4, 0.6, 0.4),
            (10.0, 5.6, 0.1, 0.9, 0.1),
        ]) {
            assert!((quad.rect[2] - length).abs() < 1.0e-4, "{:?}", quad.rect);
            assert!((quad.rect[3] - width).abs() < 1.0e-4, "{:?}", quad.rect);
            assert!((quad.color[0] - red).abs() < 1.0e-5, "{:?}", quad.color);
            assert!((quad.color[2] - blue).abs() < 1.0e-5, "{:?}", quad.color);
            assert!((quad.color[3] - alpha).abs() < 1.0e-5, "{:?}", quad.color);
            assert_eq!(quad.depth, 0.5);
            assert_eq!(quad.rotation, 0.0);
        }
        assert!((quads[0].rect[0] - 25.0).abs() < 1.0e-4);
        assert!((quads[1].rect[0] - 45.0).abs() < 1.0e-4);
        assert!((quads[2].rect[0] - 65.0).abs() < 1.0e-4);
    }

    #[test]
    fn tile_with_scale_one_matches_stretch_and_fractional_scale_uses_part_of_the_texture() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = trail_strip(&[-0.5, -0.25, 0.0, 0.25]);
        let stretch = particle_trail_strip_quads(
            &strip,
            Some(&trail_texture(ParticleTrailTextureMode::Stretch, 1.0)),
            Mat4::IDENTITY,
            viewport,
        );
        let tile = particle_trail_strip_quads(
            &strip,
            Some(&trail_texture(ParticleTrailTextureMode::Tile, 1.0)),
            Mat4::IDENTITY,
            viewport,
        );
        assert_eq!(tile.len(), stretch.len());
        for (tile, stretch) in tile.iter().zip(&stretch) {
            assert_eq!(tile.uv, stretch.uv);
            assert_eq!(tile.rect, stretch.rect);
        }

        // A 0.5 scale uses only the first half of the texture: one quad, no split.
        let half = particle_trail_strip_quads(
            &strip,
            Some(&trail_texture(ParticleTrailTextureMode::Tile, 0.5)),
            Mat4::IDENTITY,
            viewport,
        );
        assert_eq!(half.len(), 3);
        assert_eq!(half[0].uv, [0.0, 0.0, 1.0 / 6.0, 1.0]);
        assert_eq!(half[2].uv[2], 0.5);
    }

    fn legacy_fixture_state() -> TrailState {
        let mut state = TrailState::new(
            ParticleTrail3D {
                lifetime: 10.0,
                min_vertex_distance: 0.0,
                max_points: 8,
                width_start: 5.3,
                width_end: 0.35,
                alpha_start: 0.91,
                alpha_end: 0.17,
                ..ParticleTrail3D::default()
            },
            [0.0, 0.0, 0.0],
        );
        state.sample([1.0, 0.0, 0.0], 0.113, 1.0);
        state.sample([2.0, 0.0, 0.0], 0.291, 1.0);
        state.sample([3.0, 0.0, 0.0], 0.537, 1.0);
        state
    }

    fn legacy_fixture_particle() -> Particle3D {
        Particle3D {
            position: [3.0, 0.0, 0.0],
            velocity: [0.0; 3],
            age: 0.61,
            lifetime: 1.0,
            color: [0.13, 0.57, 0.91, 0.77],
            end_color: [0.31, 0.05, 0.67, 0.23],
            size: 2.0,
            end_size: 2.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        }
    }

    fn state_with_ages(config: ParticleTrail3D, ages: &[f32]) -> TrailState {
        TrailState {
            config,
            points: ages
                .iter()
                .enumerate()
                .map(|(index, &age)| TrailPoint {
                    position: [index as f32, 0.0, 0.0],
                    age,
                })
                .collect(),
        }
    }

    fn snapshot_particle(color: [f32; 4], end_color: [f32; 4], size: f32) -> Particle3D {
        Particle3D {
            position: [0.0; 3],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color,
            end_color,
            size,
            end_size: size,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        }
    }

    #[test]
    fn legacy_trail_snapshot_bits_are_frozen_from_the_pre_curve_implementation() {
        let strip = legacy_fixture_state().snapshot(0, &legacy_fixture_particle());
        assert_eq!(strip.points.len(), 4);
        let widths = [0x3eb3_3333_u32, 0x4000_0000, 0x4069_999a, 0x40a9_999a];
        let colors: [[u32; 4]; 4] = [
            [0x3e05_1eb8, 0x3f11_eb85, 0x3f68_f5c3, 0x3e06_0aa6],
            [0x3e19_f2ba, 0x3f02_e0a0, 0x3f62_046d, 0x3e97_3fc3],
            [0x3e3a_c1d2, 0x3ed6_5d3a, 0x3f57_14ba, 0x3ed0_24c3],
            [0x3e68_198f, 0x3e94_de7f, 0x3f47_f77b, 0x3edf_a6a3],
        ];
        for (index, point) in strip.points.iter().enumerate() {
            assert_eq!(point.width.to_bits(), widths[index], "width at {index}");
            for channel in 0..4 {
                assert_eq!(
                    point.color[channel].to_bits(),
                    colors[index][channel],
                    "color[{channel}] at {index}"
                );
            }
        }
    }

    #[test]
    fn identity_trail_curves_reproduce_the_legacy_snapshot_bits_exactly() {
        let legacy = legacy_fixture_state().snapshot(0, &legacy_fixture_particle());
        let mut state = legacy_fixture_state();
        state.config.width_over_trail = Some(ParticleCurve3D::default());
        state.config.color_over_trail = Some(ParticleGradient3D::default());
        let identity = state.snapshot(0, &legacy_fixture_particle());
        assert_eq!(identity.points.len(), legacy.points.len());
        for (index, (identity, legacy)) in identity.points.iter().zip(&legacy.points).enumerate() {
            assert_eq!(
                identity.width.to_bits(),
                legacy.width.to_bits(),
                "width at {index}"
            );
            for channel in 0..4 {
                assert_eq!(
                    identity.color[channel].to_bits(),
                    legacy.color[channel].to_bits(),
                    "color[{channel}] at {index}"
                );
            }
        }
    }

    #[test]
    fn width_over_trail_scales_the_taper_at_the_along_position() {
        let config = ParticleTrail3D {
            lifetime: 10.0,
            width_start: 4.0,
            width_end: 2.0,
            alpha_start: 1.0,
            alpha_end: 0.0,
            width_over_trail: Some(ParticleCurve3D::from_keys(vec![
                ParticleCurveKey3D {
                    time: 0.0,
                    value: 0.5,
                },
                ParticleCurveKey3D {
                    time: 0.5,
                    value: 1.0,
                },
                ParticleCurveKey3D {
                    time: 1.0,
                    value: 2.0,
                },
            ])),
            ..ParticleTrail3D::default()
        };
        // Ages are deliberately not proportional to `along`: the curve must be
        // sampled at the along coordinate, not at the particle progress.
        let state = state_with_ages(config, &[0.0, 0.01, 0.05, 0.5, 0.99]);
        let strip = state.snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], 1.0));
        let widths: Vec<f32> = strip.points.iter().map(|point| point.width).collect();
        assert_eq!(widths, vec![1.0, 1.875, 3.0, 5.25, 8.0]);
    }

    #[test]
    fn width_over_trail_clamps_outside_the_authored_key_range() {
        let state = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                width_over_trail: Some(ParticleCurve3D::from_keys(vec![
                    ParticleCurveKey3D {
                        time: 0.25,
                        value: 0.5,
                    },
                    ParticleCurveKey3D {
                        time: 0.75,
                        value: 2.0,
                    },
                ])),
                ..ParticleTrail3D::default()
            },
            &[0.0, 0.5, 1.0],
        );
        let strip = state.snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], 1.0));
        let widths: Vec<f32> = strip.points.iter().map(|point| point.width).collect();
        assert_eq!(widths, vec![2.0, 5.0, 8.0]);
    }

    #[test]
    fn color_over_trail_gradient_multiplies_inherited_rgba_and_alpha_ramp() {
        let state = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                alpha_start: 0.5,
                alpha_end: 0.0,
                color_over_trail: Some(ParticleGradient3D::from_keys(vec![
                    ParticleGradientKey3D {
                        time: 0.0,
                        color: [1.0, 0.0, 0.0, 0.5],
                    },
                    ParticleGradientKey3D {
                        time: 0.5,
                        color: [0.0, 1.0, 0.0, 0.5],
                    },
                    ParticleGradientKey3D {
                        time: 1.0,
                        color: [0.0, 0.0, 1.0, 1.0],
                    },
                ])),
                ..ParticleTrail3D::default()
            },
            &[0.0, 0.125, 0.25, 0.375, 0.5],
        );
        let particle = snapshot_particle([1.0, 0.5, 0.25, 1.0], [0.0, 0.5, 1.0, 0.5], 1.0);
        let strip = state.snapshot(0, &particle);
        // `along` = 0, .25, .5, .75, 1 while `progress` = 0, .125, .25, .375,
        // .5: the gradient is sampled along, the inherited colour by progress.
        let expected: [[f32; 4]; 5] = [
            [1.0, 0.0, 0.0, 0.0],
            [0.4375, 0.25, 0.0, 0.05859375],
            [0.0, 0.5, 0.0, 0.109375],
            [0.0, 0.25, 0.265625, 0.228515625],
            [0.0, 0.0, 0.625, 0.375],
        ];
        for (index, point) in strip.points.iter().enumerate() {
            for channel in 0..4 {
                assert_eq!(
                    point.color[channel], expected[index][channel],
                    "color[{channel}] at {index}"
                );
            }
        }
    }

    #[test]
    fn inherit_particle_color_false_uses_neutral_white_with_alpha_fade_only() {
        let base = ParticleTrail3D {
            lifetime: 10.0,
            width_start: 4.0,
            width_end: 2.0,
            alpha_start: 1.0,
            alpha_end: 0.0,
            inherit_particle_color: false,
            ..ParticleTrail3D::default()
        };
        let particle = snapshot_particle([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0], 1.0);
        // Ages are unrelated to `along`: inherit=false ignores them entirely.
        let state = state_with_ages(base.clone(), &[0.0, 0.01, 0.4, 0.9, 0.99]);
        let strip = state.snapshot(0, &particle);
        let along = [0.0, 0.25, 0.5, 0.75, 1.0];
        for (index, point) in strip.points.iter().enumerate() {
            assert_eq!(point.color, [1.0, 1.0, 1.0, along[index]], "at {index}");
        }
        // The same config with inherit=true carries the red -> blue particle ramp.
        let inherited = state_with_ages(
            ParticleTrail3D {
                inherit_particle_color: true,
                ..base.clone()
            },
            &[0.0, 0.01, 0.4, 0.9, 0.99],
        )
        .snapshot(0, &particle);
        assert!(
            inherited
                .points
                .iter()
                .any(|point| point.color[0] != 1.0 || point.color[2] != 0.0),
            "inherited strip keeps the particle colour ramp"
        );

        // color_over_trail still applies on top of the neutral white base.
        let gradient_state = state_with_ages(
            ParticleTrail3D {
                color_over_trail: Some(ParticleGradient3D::constant([0.5, 0.25, 0.75, 0.5])),
                ..base
            },
            &[0.0, 0.1, 0.3],
        );
        let strip = gradient_state.snapshot(0, &particle);
        for (point, alpha) in strip.points.iter().zip([0.0, 0.25, 0.5]) {
            assert_eq!(point.color, [0.5, 0.25, 0.75, alpha]);
        }
    }

    #[test]
    fn size_affects_width_multiplies_width_by_the_current_particle_size() {
        let config = ParticleTrail3D {
            lifetime: 10.0,
            width_start: 4.0,
            width_end: 2.0,
            size_affects_width: true,
            ..ParticleTrail3D::default()
        };
        let state = state_with_ages(config.clone(), &[0.0, 0.25, 0.5, 0.75, 1.0]);
        let widths_for = |size: f32| -> Vec<f32> {
            state
                .snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], size))
                .points
                .iter()
                .map(|point| point.width)
                .collect()
        };
        assert_eq!(widths_for(2.0), vec![4.0, 5.0, 6.0, 7.0, 8.0]);
        assert_eq!(widths_for(0.5), vec![1.0, 1.25, 1.5, 1.75, 2.0]);
        assert_eq!(widths_for(1.0), vec![2.0, 2.5, 3.0, 3.5, 4.0]);

        // Without the flag the particle size is ignored.
        let plain_state = state_with_ages(
            ParticleTrail3D {
                size_affects_width: false,
                ..config
            },
            &[0.0, 0.25, 0.5, 0.75, 1.0],
        );
        let plain: Vec<f32> = plain_state
            .snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], 2.0))
            .points
            .iter()
            .map(|point| point.width)
            .collect();
        assert_eq!(plain, vec![2.0, 2.5, 3.0, 3.5, 4.0]);
    }

    #[test]
    fn size_affects_width_composes_with_the_width_curve_and_clamps() {
        let state = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                width_over_trail: Some(ParticleCurve3D::constant(0.5)),
                size_affects_width: true,
                ..ParticleTrail3D::default()
            },
            &[0.0, 0.5, 1.0],
        );
        let widths: Vec<f32> = state
            .snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], 3.0))
            .points
            .iter()
            .map(|point| point.width)
            .collect();
        assert_eq!(widths, vec![6.0, 6.0, 6.0], "4 * 0.5 * 3");

        // 64 (max width) * 16 (max curve) * 64 (max particle size) = 65536.
        let clamped = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 64.0,
                width_end: 64.0,
                width_over_trail: Some(ParticleCurve3D::constant(16.0)),
                size_affects_width: true,
                ..ParticleTrail3D::default()
            },
            &[0.0, 1.0],
        )
        .snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], 64.0));
        assert_eq!(ParticleTrail3D::MAX_EFFECTIVE_WIDTH, 1024.0);
        assert!(
            clamped
                .points
                .iter()
                .all(|point| point.width == ParticleTrail3D::MAX_EFFECTIVE_WIDTH)
        );

        // Defensive: a non-finite size yields a finite, cullable zero width.
        let nan = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                size_affects_width: true,
                ..ParticleTrail3D::default()
            },
            &[0.0],
        )
        .snapshot(0, &snapshot_particle([1.0; 4], [1.0; 4], f32::NAN));
        assert_eq!(nan.points[0].width, 0.0);
    }

    #[test]
    fn size_affects_lifetime_scales_the_vertex_age_cap_and_clamps() {
        let config = ParticleTrail3D {
            lifetime: 1.0,
            min_vertex_distance: 0.0,
            max_points: 8,
            size_affects_lifetime: true,
            ..ParticleTrail3D::default()
        };
        let mut state = TrailState::new(config.clone(), [0.0; 3]);
        for (x, age) in [(1.0, 0.5), (2.0, 1.2), (3.0, 1.9), (4.0, 2.05)] {
            state.sample([x, 0.0, 0.0], age, 2.0);
        }
        let ages: Vec<f32> = state.points.iter().map(|point| point.age).collect();
        assert_eq!(
            ages,
            vec![0.5, 1.2, 1.9, 2.05],
            "size 2 doubles the 1 s cap"
        );
        let mut unscaled = TrailState::new(
            ParticleTrail3D {
                size_affects_lifetime: false,
                ..config.clone()
            },
            [0.0; 3],
        );
        for (x, age) in [(1.0, 0.5), (2.0, 1.2), (3.0, 1.9), (4.0, 2.05)] {
            unscaled.sample([x, 0.0, 0.0], age, 2.0);
        }
        let ages: Vec<f32> = unscaled.points.iter().map(|point| point.age).collect();
        assert_eq!(ages, vec![1.2, 1.9, 2.05]);
        // The scaled cap is clamped to the authored lifetime bounds:
        // 60 * 100 = 6000 -> 60, 0.01 * 0.001 -> 0.01.
        let huge = TrailState::new(
            ParticleTrail3D {
                lifetime: 60.0,
                ..config.clone()
            },
            [0.0; 3],
        );
        assert_eq!(
            huge.effective_lifetime(100.0),
            ParticleTrail3D::MAX_LIFETIME
        );
        assert_eq!(huge.effective_lifetime(2.0), 60.0);
        assert_eq!(huge.effective_lifetime(f32::NAN), 60.0);
        let tiny = TrailState::new(
            ParticleTrail3D {
                lifetime: ParticleTrail3D::MIN_LIFETIME,
                ..config
            },
            [0.0; 3],
        );
        assert_eq!(
            tiny.effective_lifetime(0.001),
            ParticleTrail3D::MIN_LIFETIME
        );
        assert_eq!(unscaled.effective_lifetime(100.0), 1.0);
    }

    #[test]
    fn trail_curves_do_not_change_texture_uvs_or_tile_splits() {
        let viewport = Vec2::new(100.0, 100.0);
        let texture = trail_texture(ParticleTrailTextureMode::Tile, 2.0);
        let positions = [
            [-0.5, 0.0, 0.5],
            [-0.25, 0.0, 0.5],
            [0.0, 0.0, 0.5],
            [0.25, 0.0, 0.5],
        ];
        let ages = [0.0, 0.25, 0.5, 0.75];
        let plain_state = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                alpha_start: 1.0,
                alpha_end: 0.0,
                ..ParticleTrail3D::default()
            },
            &ages,
        );
        let curved_state = state_with_ages(
            ParticleTrail3D {
                lifetime: 10.0,
                width_start: 4.0,
                width_end: 4.0,
                alpha_start: 1.0,
                alpha_end: 0.0,
                width_over_trail: Some(ParticleCurve3D::from_keys(vec![
                    ParticleCurveKey3D {
                        time: 0.0,
                        value: 0.5,
                    },
                    ParticleCurveKey3D {
                        time: 1.0,
                        value: 2.0,
                    },
                ])),
                color_over_trail: Some(ParticleGradient3D::constant([1.0, 0.5, 0.25, 0.75])),
                ..ParticleTrail3D::default()
            },
            &ages,
        );
        let particle = snapshot_particle([1.0; 4], [1.0; 4], 1.0);
        let mut plain = plain_state.snapshot(0, &particle);
        let mut curved = curved_state.snapshot(0, &particle);
        for (strip, points) in [(&mut plain, &positions), (&mut curved, &positions)] {
            for (point, position) in strip.points.iter_mut().zip(points) {
                point.position = *position;
            }
        }
        let plain_quads =
            particle_trail_strip_quads(&plain, Some(&texture), Mat4::IDENTITY, viewport);
        let curved_quads =
            particle_trail_strip_quads(&curved, Some(&texture), Mat4::IDENTITY, viewport);
        assert_eq!(curved_quads.len(), plain_quads.len());
        assert_eq!(curved_quads.len(), 4, "tile boundary split stays intact");
        for (plain, curved) in plain_quads.iter().zip(&curved_quads) {
            assert_eq!(
                curved.uv, plain.uv,
                "UVs and tile splits are curve-independent"
            );
            assert_eq!(curved.rect[2], plain.rect[2], "segment length is unchanged");
            assert_eq!(curved.depth, plain.depth);
            assert_eq!(curved.rotation, plain.rotation);
        }
        assert_ne!(curved_quads[0].rect[3], plain_quads[0].rect[3]);
        assert_ne!(curved_quads[0].color, plain_quads[0].color);
        let untextured = particle_trail_strip_quads(&curved, None, Mat4::IDENTITY, viewport);
        assert!(
            untextured
                .iter()
                .all(|quad| quad.uv == [0.0, 0.0, 1.0, 1.0])
        );
    }
}

impl ParticleSystem {
    /// Every texture key referenced by an emitter tracked by this system
    /// (active emitters plus retired emitters still holding live particles),
    /// including both billboard textures ([`ParticleEmitter3D::texture`]) and
    /// trail textures ([`ParticleTrail3D::texture`]). Hosts use this to
    /// refresh their particle texture cache before building textured billboard
    /// and trail batches. Trail keys captured at birth are included as well,
    /// so replacing an emitter cannot drop a texture a live trail still uses.
    #[must_use]
    pub fn particle_texture_keys(&self) -> std::collections::BTreeSet<&str> {
        self.emitters
            .iter()
            .flat_map(|state| {
                state.emitter.texture.as_deref().into_iter().chain(
                    state
                        .emitter
                        .trail
                        .as_ref()
                        .and_then(|trail| trail.texture.as_deref()),
                )
            })
            .chain(
                self.particle_trails
                    .iter()
                    .filter_map(|trail| trail.as_deref().and_then(TrailState::texture)),
            )
            .collect()
    }

    /// Whether any live particle's captured trail settings carry a texture.
    /// Hosts use this as the switch for the textured trail path; `false` keeps
    /// the legacy untextured trail geometry bit-for-bit unchanged.
    #[must_use]
    pub fn has_textured_trails(&self) -> bool {
        self.particle_trails.iter().any(|trail| {
            trail
                .as_deref()
                .is_some_and(|trail| trail.texture().is_some())
        })
    }

    /// Every trail texture key referenced by a live trail history (captured at
    /// the particle's birth). Hosts that need to distinguish trail textures
    /// (for example to preload or bind them) can use this subset of
    /// [`Self::particle_texture_keys`].
    #[must_use]
    pub fn trail_texture_keys(&self) -> std::collections::BTreeSet<&str> {
        self.particle_trails
            .iter()
            .filter_map(|trail| trail.as_deref().and_then(TrailState::texture))
            .collect()
    }

    /// Logical trail texture key for the live particle at `index`, or `None`
    /// when the particle has no trail, its captured trail is untextured, or
    /// the index is out of range.
    #[must_use]
    pub fn trail_texture(&self, particle_index: usize) -> Option<&str> {
        self.particle_trails
            .get(particle_index)?
            .as_deref()?
            .texture()
    }

    /// Captured trail texture settings for the live particle at `index`, or
    /// `None` when it has no trail, its trail is untextured, or the index is
    /// out of range. The settings come from the trail config captured when the
    /// particle was born (like its width and alpha), so changing an emitter's
    /// trail with [`Self::set_emitter`] only affects particles spawned after.
    #[must_use]
    pub fn trail_texture_settings(&self, particle_index: usize) -> Option<ParticleTrailTexture3D> {
        self.particle_trails
            .get(particle_index)?
            .as_deref()?
            .texture_settings()
    }
}
