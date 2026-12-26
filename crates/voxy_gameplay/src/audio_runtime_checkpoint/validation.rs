//! Bounds and validation helpers for audio runtime checkpoints.

use super::*;

/// Previous-listener motion baseline and listener-level checkpoint state.
/// `forward`/`up`, `volume`, `pause` and `velocity_update_mode` are optional
/// so legacy wires keep restoring with defaults.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListenerMotion {
    pub(super) position: [f32; 3],
    pub(super) right: [f32; 3],
    /// Normalized listener forward (`-Z`) axis; legacy wires omit forward/up
    /// and reconstruct a world-up basis from `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) forward: Option<[f32; 3]>,
    /// Normalized listener up (`+Y`) axis; present iff `forward` is present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) up: Option<[f32; 3]>,
    pub(super) velocity: [f32; 3],
    /// Master listener volume bits; legacy wires omit it and restore `1.0`.
    /// Omitted when the legacy default `1.0` is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) volume: Option<u32>,
    /// Listener pause flag; omitted on legacy wires and when `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pause: Option<bool>,
    /// Listener `velocity_update_mode`; omitted at legacy/default `auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) velocity_update_mode: Option<AudioVelocityUpdateMode>,
}

/// Bound for saved motion-baseline positions and listener axes (metres).
pub(super) const MOTION_POSITION_LIMIT_M: f32 = 1_000_000.0;

pub(super) fn valid_motion_position(position: [f32; 3]) -> bool {
    position
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MOTION_POSITION_LIMIT_M)
}

pub(super) fn valid_motion_velocity(velocity: [f32; 3]) -> bool {
    velocity
        .iter()
        .all(|value| value.is_finite() && f64::from(value.abs()) <= DOPPLER_VELOCITY_LIMIT_M_S)
}

pub(super) fn valid_listener_right(right: [f32; 3]) -> bool {
    valid_motion_position(right)
        && right
            .iter()
            .map(|value| f64::from(*value).powi(2))
            .sum::<f64>()
            > 1e-12
}

pub(super) fn valid_listener_axis(axis: [f32; 3]) -> bool {
    if !valid_motion_position(axis) {
        return false;
    }
    let length_squared = axis
        .iter()
        .map(|value| f64::from(*value).powi(2))
        .sum::<f64>();
    length_squared.is_finite() && (length_squared - 1.0).abs() <= 1e-3
}

pub(super) fn normalize_listener_axis(axis: [f32; 3]) -> Option<[f32; 3]> {
    if !valid_motion_position(axis) {
        return None;
    }
    let length_squared = axis
        .iter()
        .map(|value| f64::from(*value).powi(2))
        .sum::<f64>();
    if !length_squared.is_finite() || length_squared <= 1e-12 {
        return None;
    }
    let inverse = length_squared.sqrt().recip();
    Some(axis.map(|value| (f64::from(value) * inverse) as f32))
}

/// Reconstructs a listener basis for legacy motion baselines that predate
/// `forward`/`up`: assumes world up (`+Y`) and derives `forward = up × right`,
/// `up = right × forward`, normalized. New wires always serialize the true
/// listener basis.
pub(super) fn fallback_listener_basis(right: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let right = glam::Vec3::from_array(right).normalize_or_zero();
    let world_up = glam::Vec3::Y;
    let forward = world_up.cross(right);
    let forward = if forward.length_squared() > 1e-12 {
        forward.normalize()
    } else {
        glam::Vec3::NEG_Z
    };
    let up = right.cross(forward).normalize_or_zero();
    let up = if up.length_squared() > 1e-12 {
        up
    } else {
        world_up
    };
    (forward.to_array(), up.to_array())
}

pub(super) fn valid_doppler_pitch(value: f32) -> bool {
    value.is_finite() && (0.25..=4.0).contains(&value)
}

/// Validates a saved nonzero per-voice ITD against the source/listener motion
/// baseline over the authored `-50..=60 °C` speed-of-sound range. Zero ITD is
/// the legacy/centered bypass and is always accepted. Non-spatial sources must
/// stay at zero. Legacy/partial wires with both baselines absent retain the
/// documented acceptance (mixer bounds/delay-memory checks apply, and the next
/// sync re-derives ITD). A present source baseline (`previous_position`) with no
/// listener baseline rejects nonzero ITD because the lateral geometry is
/// unverifiable; the motion validator separately rejects a listener baseline
/// without a source baseline.
pub(super) fn valid_source_itd(
    descriptor: &AudioSource,
    source_position: Option<[f32; 3]>,
    listener: Option<AudioListenerSnapshot>,
    itd: f32,
    elevation_itd: Option<f32>,
) -> bool {
    let weight = descriptor.spatial_weight();
    let elevation_offset = match elevation_itd {
        None => 0.0,
        Some(value)
            if !value.is_finite()
                || value.abs() > voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS + 1e-9 =>
        {
            return false;
        }
        Some(value) => value,
    };
    if itd == 0.0 {
        return true;
    }
    if weight == 0.0 {
        return false;
    }
    let (Some(position), Some(listener)) = (source_position, listener) else {
        // Both absent: legacy/partial wire acceptance. Source baseline present
        // but listener baseline absent: reject nonzero ITD.
        return source_position.is_none();
    };
    // The saved elevation offset is already scaled by the spatial blend weight
    // (`spatial_blend`), so recover the raw geometric offset before adding it
    // to the Woodworth delay and scaling the total back by weight.
    let raw_elevation = if weight == 1.0 {
        elevation_offset
    } else {
        elevation_offset / weight
    };
    let at = |temperature_c| {
        let raw =
            (crate::source_itd_seconds(listener.position, listener.right, position, temperature_c)
                + raw_elevation)
                .clamp(
                    -voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                    voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                );
        if weight == 1.0 { raw } else { raw * weight }
    };
    let low = at(voxy_audio::ATMOSPHERE_MIN_TEMPERATURE_C);
    let high = at(voxy_audio::ATMOSPHERE_MAX_TEMPERATURE_C);
    (low.min(high) - 1e-6..=low.max(high) + 1e-6).contains(&itd)
}

/// Validates a saved nonzero head-shadow strength against the source/listener
/// geometry (`|azimuth|/(pi/2)`; strength is atmosphere-independent). Zero
/// strength is the legacy bypass and always accepted. Non-spatial sources and
/// nonzero strength with zero ITD are rejected; a source baseline without a
/// listener baseline rejects nonzero strength, while both-baselines-absent
/// legacy/partial wires retain acceptance mirroring [`valid_source_itd`].
pub(super) fn valid_source_head_shadow(
    descriptor: &AudioSource,
    source_position: Option<[f32; 3]>,
    listener: Option<AudioListenerSnapshot>,
    itd: f32,
    strength: f32,
) -> bool {
    let weight = descriptor.spatial_weight();
    if strength == 0.0 {
        return true;
    }
    if weight == 0.0 || itd == 0.0 {
        return false;
    }
    let (Some(position), Some(listener)) = (source_position, listener) else {
        return source_position.is_none();
    };
    let expected = crate::source_head_shadow_strength(listener.position, listener.right, position);
    let expected = if weight == 1.0 {
        expected
    } else {
        expected * weight
    };
    (strength - expected).abs() <= 1e-5
}
pub(super) fn extended_pinna_wire(voice: &VoiceWire) -> bool {
    voice.pinna_notch_depth.is_some()
        || voice.pinna_notch_state.is_some()
        || voice.pinna_elevation_itd.is_some()
        || voice.pinna_elevation_ild.is_some()
}

/// Validates saved pinna state against the listener/source geometry.
///
/// A wire with none of the extended notch/elevation fields is the legacy
/// cutoff-only shape: cutoff `None` is the exact bypass and cutoff `Some` is
/// checked against [`crate::source_pinna_cutoff_hz`] with the prior null/zero
/// geometry rules. An extended wire must carry a cutoff and match the full
/// [`crate::source_pinna_cue`] (cutoff, notch depth, elevation ITD offset and
/// elevation ILD) within `1e-2 Hz` / `1e-5` / `1e-7 s` / `1e-4 dB`; geometry
/// that now bypasses the cue rejects extended state. Non-spatial sources and
/// source-baseline-without-listener reject saved cues; both-baselines-absent
/// partial wires retain acceptance mirroring ITD/head-shadow.
pub(super) fn valid_source_pinna(
    descriptor: &AudioSource,
    source_position: Option<[f32; 3]>,
    listener: Option<AudioListenerSnapshot>,
    voice: &VoiceWire,
) -> bool {
    let weight = descriptor.spatial_weight();
    let cutoff = voice.pinna_cutoff_hz.map(f32::from_bits);
    let notch_depth = voice.pinna_notch_depth.map(f32::from_bits);
    let elevation_itd = voice.pinna_elevation_itd.map(f32::from_bits);
    let elevation_ild = voice.pinna_elevation_ild.map(f32::from_bits);
    if let Some(value) = cutoff
        && (!value.is_finite() || value <= 0.0 || value > voxy_audio::PINNA_MAX_CUTOFF_HZ)
    {
        return false;
    }
    if let Some(value) = notch_depth
        && (!value.is_finite() || !(0.0..=1.0).contains(&value))
    {
        return false;
    }
    if let Some(value) = elevation_itd
        && (!value.is_finite() || value.abs() > voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS + 1e-9)
    {
        return false;
    }
    if let Some(value) = elevation_ild
        && (!value.is_finite() || value.abs() > voxy_audio::PINNA_ELEVATION_ILD_MAX_DB + 1e-9)
    {
        return false;
    }
    if extended_pinna_wire(voice) {
        let Some(cutoff) = cutoff else {
            return false;
        };
        if weight == 0.0 {
            return false;
        }
        let (Some(position), Some(listener)) = (source_position, listener) else {
            return source_position.is_none();
        };
        let Some(expected) = crate::source_pinna_cue(
            listener.position,
            listener.right,
            listener.forward,
            listener.up,
            position,
        ) else {
            return false;
        };
        let expected = super::super::blend_pinna_cue(expected, weight);
        let near = |saved: f32, expected: f32, tolerance: f32| {
            saved.is_finite() && expected.is_finite() && (saved - expected).abs() <= tolerance
        };
        near(cutoff, expected.cutoff_hz, 1e-2)
            && near(notch_depth.unwrap_or(0.0), expected.notch_depth, 1e-5)
            && near(
                elevation_itd.unwrap_or(0.0),
                expected.elevation_itd_seconds,
                1e-7,
            )
            && near(
                elevation_ild.unwrap_or(0.0),
                expected.elevation_ild_db,
                1e-4,
            )
    } else {
        let Some(cutoff) = cutoff else {
            return true;
        };
        if weight == 0.0 {
            return false;
        }
        let (Some(position), Some(listener)) = (source_position, listener) else {
            return source_position.is_none();
        };
        crate::source_pinna_cutoff_hz(listener.position, listener.forward, listener.up, position)
            .is_some_and(|expected| {
                let expected = super::super::blend_pinna_cue(
                    PinnaCue {
                        cutoff_hz: expected,
                        notch_depth: 0.0,
                        elevation_itd_seconds: 0.0,
                        elevation_ild_db: 0.0,
                    },
                    weight,
                );
                (cutoff - expected.cutoff_hz).abs() <= 1e-2
            })
    }
}

/// Validates the optional per-voice HRTF state against the descriptor.
///
/// HRTF is an opt-in replacement for the complete analytic cue chain. The
/// mixer checkpoint has already validated the tap/history shape, so an active
/// tap pair requires a nonzero effective spatial weight and bypassed analytic
/// cues: zero ITD bits, zero head-shadow bits, and no pinna cutoff, notch or
/// elevation state (the runtime installs those bypass values whenever HRTF is
/// active). Wires without any HRTF fields are the legacy analytic path and are
/// always accepted here.
pub(super) fn valid_source_hrtf(descriptor: &AudioSource, voice: &VoiceWire) -> bool {
    let active = voice.hrtf_left_taps.is_some()
        || voice.hrtf_right_taps.is_some()
        || voice.hrtf_state.is_some();
    if !active {
        return true;
    }
    descriptor.spatial_weight() > 0.0
        && voice.itd == 0.0_f32.to_bits()
        && voice.head_shadow == 0.0_f32.to_bits()
        && voice.pinna_cutoff_hz.is_none()
        && voice.pinna_notch_depth.is_none()
        && voice.pinna_notch_state.is_none()
        && voice.pinna_elevation_itd.is_none()
        && voice.pinna_elevation_ild.is_none()
}
