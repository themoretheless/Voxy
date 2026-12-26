use glam::{Quat, Vec2, Vec3};

use super::EyeError;
use super::error::fail;
use super::noise::random01;
use super::physiology::{minimum_jerk_saccade_progress, pupil_diameter_mm};

/// A renderer-neutral eye pose. Rotation is around the globe center; the resting
/// gaze axis is `+Z`. Pupil diameter is an absolute anatomical value in millimeters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyePose {
    pub gaze_rotation: Quat,
    pub pupil_diameter_mm: f32,
}

impl EyePose {
    #[must_use]
    pub fn neutral(pupil_diameter_mm: f32) -> Self {
        Self {
            gaze_rotation: Quat::IDENTITY,
            pupil_diameter_mm,
        }
    }

    /// Positive yaw looks toward `+X`; positive pitch looks toward `+Y`.
    #[must_use]
    pub fn from_gaze_angles(yaw_deg: f32, pitch_deg: f32, pupil_diameter_mm: f32) -> Self {
        Self {
            gaze_rotation: gaze_rotation(Vec2::new(yaw_deg, pitch_deg)),
            pupil_diameter_mm,
        }
    }

    #[must_use]
    pub fn gaze_direction(self) -> Vec3 {
        self.gaze_rotation * Vec3::Z
    }

    pub(crate) fn validate(self) -> Result<(), EyeError> {
        if !self.gaze_rotation.is_finite()
            || (self.gaze_rotation.length_squared() - 1.0).abs() > 1e-3
            || !self.pupil_diameter_mm.is_finite()
        {
            return Err(fail(
                "eye pose must contain a unit rotation and finite pupil diameter",
            ));
        }
        Ok(())
    }
}

/// Per-frame inputs for [`EyeAnimator`]. `None` enables deterministic autonomic
/// saccades. Adapting luminance is expressed in `cd/m²`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeControl {
    pub gaze_direction: Option<Vec3>,
    pub luminance_cd_m2: f32,
    pub micro_movements: bool,
}

impl Default for EyeControl {
    fn default() -> Self {
        Self {
            gaze_direction: None,
            luminance_cd_m2: 1_000.0,
            micro_movements: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Saccade {
    start: Vec2,
    target: Vec2,
    started_at: f32,
    duration: f32,
}

/// Stateful human-like gaze and pupil animation. Saccades use a minimum-jerk
/// trajectory; fixation adds sub-degree drift and tremor. Pupil constriction and
/// dilation use different exponential time constants.
#[derive(Clone, Debug)]
pub struct EyeAnimator {
    seed: u64,
    time: f32,
    gaze: Vec2,
    explicit_target: Option<Vec2>,
    saccade: Option<Saccade>,
    next_autonomic_saccade: f32,
    saccade_index: u64,
    pupil_mm: f32,
}

impl Default for EyeAnimator {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EyeAnimator {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            time: 0.0,
            gaze: Vec2::ZERO,
            explicit_target: None,
            saccade: None,
            next_autonomic_saccade: 0.35 + random01(seed, 90_000) * 0.55,
            saccade_index: 0,
            pupil_mm: pupil_diameter_mm(EyeControl::default().luminance_cd_m2),
        }
    }

    #[must_use]
    pub fn time_seconds(&self) -> f32 {
        self.time
    }

    /// Advances the animation and returns an absolute pose suitable for
    /// [`GeneratedEye::apply_pose`](super::GeneratedEye::apply_pose).
    pub fn update(&mut self, delta_seconds: f32, control: EyeControl) -> Result<EyePose, EyeError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(fail("eye animation delta must be finite and nonnegative"));
        }
        if !control.luminance_cd_m2.is_finite() || control.luminance_cd_m2 < 0.0 {
            return Err(fail(
                "eye adapting luminance must be finite and nonnegative",
            ));
        }
        let requested_target = match control.gaze_direction {
            Some(direction) => Some(gaze_angles(direction)?),
            None => None,
        };
        let previous_time = self.time;
        self.time += delta_seconds;

        if let Some(target) = requested_target {
            let changed = self.explicit_target != Some(target)
                && self
                    .explicit_target
                    .is_none_or(|previous| previous.distance(target) > 0.20);
            if self.explicit_target.is_none() || changed {
                self.begin_saccade(target, previous_time);
            }
            self.explicit_target = Some(target);
        } else {
            self.explicit_target = None;
            if self.saccade.is_none() && self.time >= self.next_autonomic_saccade {
                let index = 91_000 + self.saccade_index * 17;
                let target = Vec2::new(
                    (random01(self.seed, index) - 0.5) * 40.0,
                    (random01(self.seed, index + 1) - 0.5) * 25.0,
                );
                self.begin_saccade(target, self.next_autonomic_saccade);
            }
        }

        if let Some(saccade) = self.saccade {
            let end = saccade.started_at + saccade.duration;
            if self.time >= end {
                self.gaze = saccade.target;
                self.saccade = None;
                if self.explicit_target.is_none() {
                    let index = 92_000 + self.saccade_index * 31;
                    self.next_autonomic_saccade = end + 0.28 + random01(self.seed, index) * 1.05;
                }
            }
        }

        let mut saccade_motion = 0.0;
        if let Some(saccade) = self.saccade {
            let phase = (self.time - saccade.started_at) / saccade.duration;
            let progress = minimum_jerk_saccade_progress(phase);
            self.gaze = saccade.start.lerp(saccade.target, progress);
            saccade_motion = 1.0 - (phase.clamp(0.0, 1.0) * 2.0 - 1.0).abs();
        }

        let target_pupil = pupil_diameter_mm(control.luminance_cd_m2);
        let tau = if target_pupil < self.pupil_mm {
            0.20
        } else {
            0.72
        };
        self.pupil_mm += (target_pupil - self.pupil_mm) * (1.0 - (-delta_seconds / tau).exp());
        let hippus = (self.time * 1.73 + random01(self.seed, 93_000) * 6.0).sin() * 0.018;
        let micro = if control.micro_movements {
            self.micro_movements() * (1.0 - saccade_motion * 0.85)
        } else {
            Vec2::ZERO
        };
        let gaze = self.gaze + micro;
        Ok(EyePose::from_gaze_angles(
            gaze.x,
            gaze.y,
            (self.pupil_mm + hippus).clamp(1.8, 8.0),
        ))
    }

    fn begin_saccade(&mut self, target: Vec2, started_at: f32) {
        let amplitude = self.gaze.distance(target);
        if amplitude < 0.08 {
            return;
        }
        let duration = (0.022 + amplitude * 0.0018).clamp(0.025, 0.16);
        self.saccade = Some(Saccade {
            start: self.gaze,
            target,
            started_at,
            duration,
        });
        self.saccade_index = self.saccade_index.wrapping_add(1);
    }

    fn micro_movements(&self) -> Vec2 {
        let t = self.time;
        let phase = random01(self.seed, 94_000) * std::f32::consts::TAU;
        Vec2::new(
            (t * 2.71 + phase).sin() * 0.048 + (t * 71.3 + phase * 0.7).sin() * 0.010,
            (t * 2.17 + phase * 1.3).cos() * 0.041 + (t * 67.9 + phase * 1.9).sin() * 0.009,
        )
    }
}

fn gaze_angles(direction: Vec3) -> Result<Vec2, EyeError> {
    let direction = direction
        .try_normalize()
        .ok_or_else(|| fail("eye gaze direction must be finite and nonzero"))?;
    if direction.z <= 0.0 {
        return Err(fail("eye gaze direction must have a positive Z component"));
    }
    Ok(Vec2::new(
        direction
            .x
            .atan2(direction.z)
            .to_degrees()
            .clamp(-55.0, 55.0),
        direction
            .y
            .atan2(direction.x.hypot(direction.z))
            .to_degrees()
            .clamp(-40.0, 40.0),
    ))
}

fn gaze_rotation(angles: Vec2) -> Quat {
    Quat::from_rotation_y(angles.x.to_radians()) * Quat::from_rotation_x(-angles.y.to_radians())
}
