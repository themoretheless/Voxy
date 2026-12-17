//! Unity-style over-lifetime curves and colour gradients.
//!
//! [`ParticleCurve3D`] is a bounded piecewise-linear scalar curve over the
//! normalised particle lifetime (`time = age / lifetime`, clamped to `0..=1`).
//! [`ParticleGradient3D`] is its RGBA counterpart, authored through
//! `ParticleEmitter3D::color_over_lifetime`. Each emitter may also carry
//! `size_over_lifetime` and `rotation_over_lifetime` scalar curves.
//!
//! # Authoring model
//!
//! A curve is a bounded list of `keys` sorted by strictly increasing `time`
//! (`0.0..=1.0`) plus a `constant` fallback used when `keys` is empty. Scalar
//! key values (and the scalar `constant`) are finite and in `0.0..=16.0`;
//! gradient `color` values (and its `constant`) are finite RGBA channels in
//! `0.0..=1.0`. At most [`ParticleCurve3D::MAX_KEYS`] keys are accepted.
//! Duplicate times are rejected because a step would be ambiguous; values
//! outside the authored key range clamp to the first/last key and values
//! between keys are linearly interpolated. An empty key list with the default
//! `constant` is the identity multiplier (`1.0` for curves, `[1, 1, 1, 1]`
//! for gradients). Deserialisation accepts a structurally valid curve of any
//! numeric range (matching the rest of the particle descriptors) and
//! [`ParticleEmitter3D::valid`] / [`ParticleSystem::build`] reject it.
//!
//! # Evaluation semantics
//!
//! Curves are evaluated once per particle per step, after the `ColorBySpeed`,
//! `SizeBySpeed` and `RotationBySpeed` stage and before billboard rotation
//! integration, at the progress of the particle's **new** age:
//! `progress = clamp(age / lifetime, 0, 1)` (the same `progress` the host
//! renderers use). They are also evaluated at `progress = 0` when a particle
//! is spawned, so an initial burst already renders the curves' first value
//! before the first step.
//!
//! * `color_over_lifetime` is a **multiplier gradient** (Unity's
//!   `ColorOverLifetime` also multiplies the start colour): the sampled RGBA
//!   multiplies the particle's spawn colour, including `color_jitter`. When
//!   present it replaces the legacy linear `color -> color_end` ramp and
//!   `color_end` is ignored for host-visible colour. Because hosts interpolate
//!   `color -> end_color` by `progress` themselves, every step writes the
//!   evaluated visible colour to **both** `Particle3D::color` and
//!   `Particle3D::end_color`, so the host interpolation
//!   `color + (end_color - color) * progress` yields exactly the sampled
//!   value. `ColorBySpeed` tints compose: `visible = spawn_color * tint_speed *
//!   gradient(progress)`.
//! * `size_over_lifetime` is a multiplier on the particle's spawn size (after
//!   `size_jitter`), bounded to `0..=16`. When present it replaces the legacy
//!   linear `size -> size_end` ramp and `size_end` is ignored. `SizeBySpeed`
//!   scale composes: `visible = spawn_size * scale_speed * curve(progress)`.
//!   Both `Particle3D::size` and `Particle3D::end_size` receive that value.
//!   The hosts' existing minimum sprite size (`max(size, 0.5)`) still applies.
//! * `rotation_over_lifetime` is a multiplier on the billboard angular
//!   velocity (radians/second): `effective = (spawn_angular_velocity +
//!   RotationBySpeed) * curve(progress)`. That effective rate is written to
//!   `Particle3D::angular_velocity` and integrated into `Particle3D::rotation`
//!   for the step. Absent keeps the legacy constant angular velocity.
//!
//! # Host alpha fade and trails
//!
//! The host renderers (native player and editor) multiply the interpolated
//! alpha by `(1 - progress)` after reading `color -> end_color`. The simulation
//! cannot switch that fade off without host changes, so the gradient alpha is
//! a **pre-fade multiplier**: the rendered alpha is
//! `spawn_alpha * gradient_alpha(progress) * (1 - progress)`. An opaque
//! gradient key at `t = 1` therefore still fades to zero. RGB is not touched by
//! the fade.
//!
//! Trail snapshots keep reading the current host-visible `color` /
//! `end_color` pair. With a gradient both endpoints are the current sample
//! (`spawn_color * gradient(progress_now)`), so every vertex of that particle's
//! strip carries the current gradient colour (times the strip's own
//! `alpha_start..alpha_end` ramp) instead of a per-vertex gradient sample.
//! Legacy `color -> color_end` trails are unchanged.
//!
//! # Resetting and legacy compatibility
//!
//! The spawn-time base values live in the parallel particle base state; the
//! curves only rewrite the host-visible fields. Removing a curve through
//! `ParticleSystem::set_emitter` therefore restores the spawn-time linear
//! `color -> color_end` / `size -> size_end` values and the spawn angular
//! velocity on the next step (and for newly spawned particles immediately).
//! Curves consume no random numbers: the legacy RNG stream and the results of
//! emitters without curves are bit-for-bit unchanged.
//!
//! Not modelled here: absolute (non-multiplier) gradients, per-axis rotation
//! curves, alpha curves independent of the gradient's alpha channel, velocity
//! curves, and `MinMaxCurve` start-value modes (constant/two constants/curve)
//! for `lifetime` / `speed` / `size`.

use super::*;

fn default_curve_constant() -> f32 {
    1.0
}
fn default_gradient_constant() -> [f32; 4] {
    [1.0; 4]
}

#[expect(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_one(value: &f32) -> bool {
    *value == 1.0
}
fn is_identity_gradient(value: &[f32; 4]) -> bool {
    *value == [1.0; 4]
}

/// Clamps a normalised lifetime position; non-finite input reads as `0.0`.
fn normalised_time(time: f32) -> f32 {
    if time.is_finite() {
        time.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// One scalar keyframe: `value` at normalised particle lifetime `time`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleCurveKey3D {
    /// Normalised particle age in `0.0..=1.0`.
    pub time: f32,
    /// Curve value at `time`, finite in `0.0..=16.0`.
    pub value: f32,
}

/// One RGBA gradient keyframe: `color` at normalised particle lifetime `time`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleGradientKey3D {
    /// Normalised particle age in `0.0..=1.0`.
    pub time: f32,
    /// Absolute RGBA multiplier at `time`, each channel finite in `0.0..=1.0`.
    pub color: [f32; 4],
}

/// Bounded piecewise-linear scalar curve over normalised particle lifetime.
///
/// Keys must be sorted by strictly increasing `time` (`0.0..=1.0`), at most
/// [`Self::MAX_KEYS`], with finite values in `0.0..=16.0`. Evaluation clamps
/// outside the key range and interpolates linearly between adjacent keys. An
/// empty key list evaluates to `constant`, which defaults to the identity
/// multiplier `1.0`. See the module documentation for the full semantics and
/// the emitter fields that consume this curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleCurve3D {
    /// Value sampled when `keys` is empty. `1.0` is the identity multiplier.
    #[serde(default = "default_curve_constant", skip_serializing_if = "is_one")]
    pub constant: f32,
    /// Sorted keyframes, at most [`ParticleCurve3D::MAX_KEYS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<ParticleCurveKey3D>,
}

impl Default for ParticleCurve3D {
    fn default() -> Self {
        Self {
            constant: default_curve_constant(),
            keys: Vec::new(),
        }
    }
}

impl ParticleCurve3D {
    /// Maximum number of keyframes accepted on one curve.
    pub const MAX_KEYS: usize = 16;
    /// Smallest accepted `constant` / keyframe value.
    pub const MIN_VALUE: f32 = 0.0;
    /// Largest accepted `constant` / keyframe value; also the upper multiplier
    /// bound for size and rotation curves.
    pub const MAX_VALUE: f32 = 16.0;

    /// A key-less curve that always returns `value`.
    #[must_use]
    pub fn constant(value: f32) -> Self {
        Self {
            constant: value,
            keys: Vec::new(),
        }
    }

    /// A keyed curve with the identity (`1.0`) constant fallback.
    #[must_use]
    pub fn from_keys(keys: Vec<ParticleCurveKey3D>) -> Self {
        Self {
            constant: default_curve_constant(),
            keys,
        }
    }

    /// Checks key count, sorted strictly increasing times, finiteness and
    /// `0.0..=16.0` bounds of every value and the constant.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.constant.is_finite()
            && (Self::MIN_VALUE..=Self::MAX_VALUE).contains(&self.constant)
            && self.keys.len() <= Self::MAX_KEYS
            && self.keys.iter().all(|key| {
                key.time.is_finite()
                    && (0.0..=1.0).contains(&key.time)
                    && key.value.is_finite()
                    && (Self::MIN_VALUE..=Self::MAX_VALUE).contains(&key.value)
            })
            && self.keys.windows(2).all(|pair| pair[0].time < pair[1].time)
    }

    /// Evaluates the curve at normalised lifetime `time`.
    ///
    /// `time` is clamped to `0..=1` (a non-finite `time` reads as `0.0`), and
    /// the result is clamped to `0.0..=16.0`; it is always finite. For a valid
    /// curve the result is the exact linear interpolation of the adjacent keys
    /// or the first/last key outside the authored range.
    #[must_use]
    pub fn sample(&self, time: f32) -> f32 {
        let time = normalised_time(time);
        let Some(first) = self.keys.first() else {
            return bounded_curve_value(self.constant);
        };
        if time <= first.time {
            return bounded_curve_value(first.value);
        }
        for pair in self.keys.windows(2) {
            if time <= pair[1].time {
                let span = pair[1].time - pair[0].time;
                let amount = if span > 0.0 {
                    (time - pair[0].time) / span
                } else {
                    0.0
                };
                return bounded_curve_value(
                    pair[0].value + (pair[1].value - pair[0].value) * amount,
                );
            }
        }
        bounded_curve_value(self.keys.last().map_or(self.constant, |key| key.value))
    }
}

fn bounded_curve_value(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(ParticleCurve3D::MIN_VALUE, ParticleCurve3D::MAX_VALUE)
    } else {
        1.0
    }
}

/// Bounded piecewise-linear RGBA gradient over normalised particle lifetime.
///
/// Keys must be sorted by strictly increasing `time` (`0.0..=1.0`), at most
/// [`Self::MAX_KEYS`], with finite channels in `0.0..=1.0`. Evaluation clamps
/// outside the key range and interpolates every channel linearly between
/// adjacent keys. An empty key list evaluates to `constant`, which defaults to
/// the identity multiplier `[1, 1, 1, 1]`. Used as the multiplier gradient of
/// `ParticleEmitter3D::color_over_lifetime`; see the module documentation for
/// the exact host-visible and alpha-fade semantics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleGradient3D {
    /// RGBA multiplier sampled when `keys` is empty. `[1, 1, 1, 1]` is the
    /// identity.
    #[serde(
        default = "default_gradient_constant",
        skip_serializing_if = "is_identity_gradient"
    )]
    pub constant: [f32; 4],
    /// Sorted gradient keyframes, at most [`ParticleGradient3D::MAX_KEYS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<ParticleGradientKey3D>,
}

impl Default for ParticleGradient3D {
    fn default() -> Self {
        Self {
            constant: default_gradient_constant(),
            keys: Vec::new(),
        }
    }
}

impl ParticleGradient3D {
    /// Maximum number of keyframes accepted on one gradient.
    pub const MAX_KEYS: usize = 16;

    /// A key-less gradient that always returns `color`.
    #[must_use]
    pub fn constant(color: [f32; 4]) -> Self {
        Self {
            constant: color,
            keys: Vec::new(),
        }
    }

    /// A keyed gradient with the identity (`[1, 1, 1, 1]`) constant fallback.
    #[must_use]
    pub fn from_keys(keys: Vec<ParticleGradientKey3D>) -> Self {
        Self {
            constant: default_gradient_constant(),
            keys,
        }
    }

    /// Checks key count, sorted strictly increasing times, finiteness and
    /// `0.0..=1.0` bounds of every channel and the constant.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_gradient_color(self.constant)
            && self.keys.len() <= Self::MAX_KEYS
            && self.keys.iter().all(|key| {
                key.time.is_finite()
                    && (0.0..=1.0).contains(&key.time)
                    && valid_gradient_color(key.color)
            })
            && self.keys.windows(2).all(|pair| pair[0].time < pair[1].time)
    }

    /// Evaluates the gradient at normalised lifetime `time`.
    ///
    /// `time` is clamped to `0..=1` (a non-finite `time` reads as `0.0`), and
    /// every channel is clamped to `0.0..=1.0`; the result is always finite.
    /// For a valid gradient the result is the exact per-channel linear
    /// interpolation of the adjacent keys or of the first/last key outside the
    /// authored range.
    #[must_use]
    pub fn sample(&self, time: f32) -> [f32; 4] {
        let time = normalised_time(time);
        let Some(first) = self.keys.first() else {
            return bounded_gradient_color(self.constant);
        };
        if time <= first.time {
            return bounded_gradient_color(first.color);
        }
        for pair in self.keys.windows(2) {
            if time <= pair[1].time {
                let span = pair[1].time - pair[0].time;
                let amount = if span > 0.0 {
                    (time - pair[0].time) / span
                } else {
                    0.0
                };
                let mut color = [0.0; 4];
                for (channel, value) in color.iter_mut().enumerate() {
                    *value = pair[0].color[channel]
                        + (pair[1].color[channel] - pair[0].color[channel]) * amount;
                }
                return bounded_gradient_color(color);
            }
        }
        bounded_gradient_color(self.keys.last().map_or(self.constant, |key| key.color))
    }
}

fn valid_gradient_color(color: [f32; 4]) -> bool {
    color
        .iter()
        .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
}

fn bounded_gradient_color(color: [f32; 4]) -> [f32; 4] {
    let mut bounded = [1.0; 4];
    for (channel, value) in bounded.iter_mut().enumerate() {
        if color[channel].is_finite() {
            *value = color[channel].clamp(0.0, 1.0);
        }
    }
    bounded
}

/// The optional over-lifetime curves of one emitter, borrowed for a step.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EmitterCurves3D<'a> {
    pub color: Option<&'a ParticleGradient3D>,
    pub size: Option<&'a ParticleCurve3D>,
    pub rotation: Option<&'a ParticleCurve3D>,
}

impl<'a> EmitterCurves3D<'a> {
    pub(super) fn from_emitter(emitter: &'a ParticleEmitter3D) -> Self {
        Self {
            color: emitter.color_over_lifetime.as_ref(),
            size: emitter.size_over_lifetime.as_ref(),
            rotation: emitter.rotation_over_lifetime.as_ref(),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.color.is_none() && self.size.is_none() && self.rotation.is_none()
    }

    /// Rewrites the host-visible fields for one particle from its spawn-time
    /// bases and the already BySpeed-modulated values.
    ///
    /// Called at spawn with `age = 0` (before any BySpeed module ran) and once
    /// per step after the BySpeed stage. Each curve replaces only its own
    /// field family and composes multiplicatively with the BySpeed values:
    ///
    /// * colour: `color = color * gradient(progress)`, `end_color = color`;
    /// * size: `size = size * size_curve(progress)`, `end_size = size`;
    /// * rotation: `angular_velocity *= rotation_curve(progress)`.
    ///
    /// With no curves set this is a no-op, keeping the legacy arithmetic
    /// bit-for-bit identical.
    #[expect(
        clippy::too_many_arguments,
        reason = "explicit host-visible fields mirror the particle write-back site"
    )]
    pub(super) fn apply(
        &self,
        age: f32,
        lifetime: f32,
        color: &mut [f32; 4],
        end_color: &mut [f32; 4],
        size: &mut f32,
        end_size: &mut f32,
        angular_velocity: &mut f32,
    ) {
        if self.is_empty() {
            return;
        }
        let progress = if lifetime > 0.0 {
            (age / lifetime).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(gradient) = self.color {
            let tint = gradient.sample(progress);
            for channel in 0..4 {
                color[channel] *= tint[channel];
            }
            *end_color = *color;
        }
        if let Some(curve) = self.size {
            let visible = *size * curve.sample(progress);
            *size = visible;
            *end_size = visible;
        }
        if let Some(curve) = self.rotation {
            *angular_velocity *= curve.sample(progress);
        }
    }
}
