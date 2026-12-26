//! Deterministic front/back and elevation pinna cues for scene audio sources.

/// Deterministic front/back + elevation pinna parameters derived from listener
/// orientation and the listener-to-source direction.
///
/// The cutoff, notch depth, elevation ITD offset and elevation ILD magnitude
/// are deterministic bounded approximations (not a measured HRTF dataset).
/// `None` means every cue is bypassed: level front-hemisphere geometry
/// (`rear <= 1e-6`, `|elevation| <= 1e-6`), coincident source, non-spatial/
/// listenerless sources, or nonfinite/degenerate listener basis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinnaCue {
    /// Bounded one-pole low-pass cutoff in Hz (`5 kHz..=20 kHz`).
    pub cutoff_hz: f32,
    /// Rear spectral-notch mix depth in `(0, 0.9]` (`0.0` for elevation-only).
    pub notch_depth: f32,
    /// Signed elevation ITD offset in seconds (`±0.00012`).
    pub elevation_itd_seconds: f32,
    /// Signed elevation ILD magnitude in dB (`±1.5`); `0.0` when the lateral
    /// component is negligible.
    pub elevation_ild_db: f32,
}
/// Full deterministic front/back + elevation pinna cue for a source relative to
/// the listener.
///
/// The source direction is `normalize(source - listener)`. Listener axes are
/// normalized: `rear = clamp(-dot(direction, forward), 0, 1)`, `elevation =
/// clamp(dot(direction, up), -1, 1)`, `lateral = dot(direction, right)`.
/// Level front-hemisphere geometry (`rear <= 1e-6`, `|elevation| <= 1e-6`),
/// coincident sources, nonfinite geometry or degenerate forward/up axes return
/// `None`, preserving the bit-exact legacy path. Otherwise:
///
/// - `cutoff_hz`: [`voxy_audio::pinna_cutoff_hz`] (rear 20→5 kHz, above
///   20→11 kHz, below 20→6.5 kHz, minimum of active cues);
/// - `notch_depth`: `rear * 0.9`, a front/back notch at 4.8 kHz (`0` when the
///   rear component is bypassed);
/// - `elevation_itd_seconds`: `elevation * 120 µs`;
/// - `elevation_ild_db`: `elevation * 1.5 dB` when `|lateral| > 1e-6` (`0`
///   for front/back/center elevation, preserving interaural balance).
///
/// Degenerate/nonfinite `right` only disables the ILD term; the other cues are
/// still derived from forward/up.
#[must_use]
pub fn source_pinna_cue(
    listener_position: [f32; 3],
    listener_right: [f32; 3],
    listener_forward: [f32; 3],
    listener_up: [f32; 3],
    source_position: [f32; 3],
) -> Option<PinnaCue> {
    if listener_position
        .iter()
        .chain(&listener_right)
        .chain(&listener_forward)
        .chain(&listener_up)
        .chain(&source_position)
        .any(|value| !value.is_finite())
    {
        return None;
    }
    let delta = std::array::from_fn::<f64, 3, _>(|axis| {
        f64::from(source_position[axis]) - f64::from(listener_position[axis])
    });
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    if !distance.is_finite() || distance <= 1.0e-6 {
        return None;
    }
    let normalize = |axis: [f32; 3]| -> Option<[f64; 3]> {
        let values = axis.map(f64::from);
        let length = values.iter().map(|value| value * value).sum::<f64>().sqrt();
        (length.is_finite() && length > 1.0e-12).then(|| values.map(|value| value / length))
    };
    let forward = normalize(listener_forward)?;
    let up = normalize(listener_up)?;
    let right = normalize(listener_right);
    let direction = delta.map(|value| value / distance);
    let dot = |basis: [f64; 3]| -> f64 {
        direction
            .iter()
            .zip(basis)
            .map(|(value, basis)| value * basis)
            .sum::<f64>()
    };
    let rear = (-dot(forward)).clamp(0.0, 1.0) as f32;
    let elevation = dot(up).clamp(-1.0, 1.0) as f32;
    let cutoff_hz = voxy_audio::pinna_cutoff_hz(rear, elevation)?;
    let lateral = right.map_or(0.0, dot) as f32;
    let elevation_active = elevation.abs() > voxy_audio::PINNA_BYPASS_EPSILON;
    let notch_depth = if rear > voxy_audio::PINNA_BYPASS_EPSILON {
        voxy_audio::pinna_notch_depth(rear)
    } else {
        0.0
    };
    Some(PinnaCue {
        cutoff_hz,
        notch_depth,
        elevation_itd_seconds: if elevation_active {
            voxy_audio::pinna_elevation_itd_seconds(elevation)
        } else {
            0.0
        },
        elevation_ild_db: if elevation_active {
            voxy_audio::pinna_elevation_ild_db(elevation, lateral)
        } else {
            0.0
        },
    })
}

/// Front/back + elevation pinna cutoff in Hz for a source relative to the
/// listener. Convenience projection of [`source_pinna_cue`] for hosts/tests that
/// only need the low-pass cutoff (see that function for geometry, bypass and
/// basis semantics).
#[must_use]
pub fn source_pinna_cutoff_hz(
    listener_position: [f32; 3],
    listener_forward: [f32; 3],
    listener_up: [f32; 3],
    source_position: [f32; 3],
) -> Option<f32> {
    source_pinna_cue(
        listener_position,
        [1.0, 0.0, 0.0],
        listener_forward,
        listener_up,
        source_position,
    )
    .map(|cue| cue.cutoff_hz)
}

/// Signed source azimuth around the listener for interaural time delay.
///
/// With `delta = source_position - listener_position` and `right` normalized to
/// the listener's interaural axis:
///
/// `azimuth = atan2(dot(delta, right), sqrt(max(|delta|^2 - dot(delta, right)^2, 0)))`
///
/// Positive azimuth means the source is on the listener's right, negative on the
/// left, and `0` means centered/front/back (or coincident/invalid geometry). The
/// result is in `[-pi/2, pi/2]`; front/back are intentionally symmetric because
/// the Woodworth primitive uses only the lateral angle.
#[must_use]
pub fn source_azimuth_radians(
    listener_position: [f32; 3],
    listener_right: [f32; 3],
    source_position: [f32; 3],
) -> f32 {
    if listener_position
        .iter()
        .chain(&listener_right)
        .chain(&source_position)
        .any(|value| !value.is_finite())
    {
        return 0.0;
    }
    let delta = std::array::from_fn::<f64, 3, _>(|axis| {
        f64::from(source_position[axis]) - f64::from(listener_position[axis])
    });
    let right = listener_right.map(f64::from);
    let right_length = right.iter().map(|value| value * value).sum::<f64>().sqrt();
    if !right_length.is_finite() || right_length <= 1.0e-12 {
        return 0.0;
    }
    let lateral = delta
        .iter()
        .zip(right)
        .map(|(delta, right)| delta * right)
        .sum::<f64>()
        / right_length;
    let distance_squared = delta.iter().map(|value| value * value).sum::<f64>();
    let forward_squared = (distance_squared - lateral * lateral).max(0.0);
    let azimuth = libm::atan2(lateral, forward_squared.sqrt());
    if azimuth.is_finite() {
        let azimuth = azimuth as f32;
        if azimuth == 0.0 { 0.0 } else { azimuth }
    } else {
        0.0
    }
}
