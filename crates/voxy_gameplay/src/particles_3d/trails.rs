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
//! at the tail). The editor, native player and browser player consume these
//! strips as tapered screen quads painted behind their billboard sprites.
//!
//! With `color_over_lifetime` set, `ParticleSystem::step` writes both `color`
//! and `end_color` to the current gradient sample
//! (`spawn_color * gradient(progress_now)`), so every vertex of the strip gets
//! that same current colour before the strip's own alpha fade; per-vertex
//! gradient sampling is not applied. Emitters without the gradient keep the
//! legacy per-vertex `color -> end_color` interpolation.

use super::*;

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
    }
}

/// One render-ready trail vertex in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleTrailVertex3D {
    /// World-space position sampled during simulation.
    pub position: [f32; 3],
    /// RGBA at the sampled particle age, including the strip alpha gradient.
    pub color: [f32; 4],
    /// Ribbon width in logical pixels at this vertex.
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
    pub(super) fn sample(&mut self, position: [f32; 3], age: f32) {
        let distance_squared = self.points.last().map_or(f32::INFINITY, |last| {
            Vec3::from_array(last.position).distance_squared(Vec3::from_array(position))
        });
        let threshold = self.config.min_vertex_distance * self.config.min_vertex_distance;
        if distance_squared > 0.0 && distance_squared >= threshold {
            self.points.push(TrailPoint { position, age });
        }
        let cutoff = age - self.config.lifetime;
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
            let mut color = [0.0; 4];
            for (channel, value) in color.iter_mut().enumerate() {
                *value = particle.color[channel]
                    + (particle.end_color[channel] - particle.color[channel]) * progress;
            }
            color[3] *=
                self.config.alpha_end + (self.config.alpha_start - self.config.alpha_end) * along;
            points.push(ParticleTrailVertex3D {
                position: point.position,
                color,
                width: self.config.width_end
                    + (self.config.width_start - self.config.width_end) * along,
            });
        }
        ParticleTrailStrip3D {
            particle_index,
            points,
        }
    }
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
        let json = serde_json::to_value(&trail).unwrap();
        assert!((json["min_vertex_distance"].as_f64().unwrap() - 0.05).abs() < 1.0e-6);
        // Every field is serde-defaulted, so an empty object is a valid trail.
        assert_eq!(
            serde_json::from_value::<ParticleTrail3D>(json.clone()).unwrap(),
            trail
        );
        let empty = serde_json::from_str::<ParticleTrail3D>("{}").unwrap();
        assert_eq!(empty, trail);
        assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"unknown":1}"#).is_err());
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
        assert!(trail.valid());
        trail.enabled = false;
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
        state.sample([0.5, 0.0, 0.0], 0.1);
        assert_eq!(state.points.len(), 1, "below min_vertex_distance");
        state.sample([1.0, 0.0, 0.0], 0.2);
        assert_eq!(state.points.len(), 2);
        state.sample([2.0, 0.0, 0.0], 0.3);
        state.sample([3.0, 0.0, 0.0], 0.4);
        assert_eq!(state.points.len(), 3, "max_points caps the strip");
        assert_eq!(state.points[0].position, [1.0, 0.0, 0.0]);
        state.sample([3.0, 0.0, 0.0], 0.5);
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
        short.sample([1.0, 0.0, 0.0], 0.2);
        short.sample([2.0, 0.0, 0.0], 0.4);
        assert_eq!(short.points.len(), 3);
        short.sample([2.0, 0.0, 0.0], 0.6);
        assert_eq!(short.points.len(), 2, "vertices older than lifetime expire");
        assert_eq!(short.points[0].position, [1.0, 0.0, 0.0]);
        short.sample([2.0, 0.0, 0.0], 2.0);
        assert_eq!(short.points.len(), 1, "the newest vertex is always kept");
    }
}
