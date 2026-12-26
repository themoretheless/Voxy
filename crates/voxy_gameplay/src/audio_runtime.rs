//! Scene-to-mixer ownership bridge. No device callback or asset registry here.
//! Spatial sources with a listener combine pan/linear distance gain with a
//! combined occlusion gain from the extraction snapshot (scene-static raycast
//! and optional voxel DDA attenuation, combined by minimum) and a low-pass formed by
//! the lower of the distance-dependent ISO 9613-1 air-absorption cutoff and the
//! occlusion muffle cutoff. Air absorption bypasses inside `near`, but occlusion
//! muffle still applies to occluded near sources, so only unoccluded near-field
//! output stays an exact bit-identical bypass. Occlusion is derived during
//! `extract_scene_audio` / `extract_scene_audio_with_voxel_world` from authored
//! scene geometry (including scene voxel cells) and is not stored in
//! checkpoint wires (the next `synchronize` re-derives it).
//! An authored low-pass `custom_cutoff_curve` resolves a distance-dependent
//! cutoff `clamp(cutoff_hz * curve(t), 10..=20000)` with `t = 0` at `near` and
//! `t = 1` at `far` (clamped outside; `t = 0` for non-spatial, listenerless or
//! degenerate ranges). The resolved cutoff retunes the authored low-pass biquad
//! and combines by `min` with the air-absorption/occlusion cutoffs before the
//! Nyquist ceiling, so `source_lowpass` reports the combined applied value; an
//! empty curve is the exact legacy path.
//! Scene reverb from the selected active [`crate::AudioReverb`] zone is applied
//! post-mix through
//! the mixer's bounded stereo reverb: containing zones win, otherwise
//! falloff-expanded candidates blend wet by normalized outside distance. Wet
//! `0`, no candidate (or at/beyond falloff), or no listener is an exact dry
//! bypass.
//! Directional cones from [`crate::AudioCone`] multiply the spatial channel gains
//! by a cone gain before the occlusion gain (the product is commutative; the
//! muffle cutoff still uses occlusion alone). Cone gain follows the snapshot
//! source forward axis (local `-Z`), interpolating with smoothstep between the
//! inner and outer angles; a missing cone, degenerate forward, non-spatial
//! source, listenerless source, or `outer_cone_degrees >= 360` stays at `1.0`.
//! Cone and occlusion are derived from scene geometry at `synchronize`.
//! Spatial sources with an active listener also derive a signed Woodworth
//! interaural time delay: `azimuth = atan2(dot(delta, right), sqrt(max(|delta|^2 -
//! dot(delta, right)^2, 0)))` (positive = source to the listener's right), then
//! `woodworth_itd_seconds(azimuth, 0.0875, atmospheric_speed_of_sound_m_s(T))`.
//! Positive ITD means the right ear leads (left ear delayed by
//! `d = min(|itd| * rate, round(0.001*rate))` samples, linearly interpolated
//! between adjacent taps; zero/exact integer taps stay bit-exact legacy);
//! negative ITD delays the right ear. The same geometry derives head-shadow
//! strength `|azimuth|/(pi/2)` (0 center/front/back, 1 at ±90°): the far ear
//! (left for positive ITD, right for negative) gets a one-pole filter whose
//! cutoff falls from 20 kHz to 1.5 kHz while the near ear is untouched, applied
//! after fractional ITD and before gain/dry/wet routing. Center, front, back,
//! coincident, non-spatial and listenerless geometry derive exact zero ITD and
//! zero head shadow and keep the legacy bit-exact mixer path. Both cues are
//! derived on every sync and local `set_source_spatial`/`set_source_range`;
//! changing geometry or atmosphere retunes delays/shadow without restarting
//! voices or moving their cursors. A non-looping voice with active ITD stays
//! alive for a `ceil(d)` bounded drain tail at clip end; enabling looping during
//! that drain cancels the tail and restarts the loop at cursor 0 (keeping delay
//! and head-shadow history), while setting ITD to zero mid-drain cancels the
//! silent tail and releases the voice immediately. Retuning a draining voice
//! keeps `max(remaining, ceil(new d))` drain frames. The drain count is ITD-only:
//! residual far-ear head-shadow IIR state is truncated at release (looping keeps
//! it). Mixer checkpoints persist
//! per-voice ITD, per-ear delay history, head-shadow strength/far-ear/filter
//! memory and an optional drain counter (legacy wires default to zero/empty).
//! Per-source authored [`crate::AudioRange`] descriptors (`AudioSourceSnapshot::range`)
//! travel as absolute clip seconds and are applied to the mixer voice: new or
//! replaced voices start at the range start, descriptor changes update the live
//! voice (`set_voice_range`), and equivalent frame bounds are a no-op. Ranges
//! follow `AudioSource::looping` (wrap to range start or stop at range end with
//! the normal bounded ITD tail), stay active across pause/resume and Doppler/
//! spatial/cone updates, and are rejected at snapshot preflight if malformed or
//! longer than the resolved clip duration. Seeks remain absolute clip time and
//! clamp into the active range. Mixer checkpoints persist optional range frame
//! bounds on each voice (legacy wires without them restore unrestricted voices);
//! the next sync re-derives ranges from the scene snapshot.
//! Elapsed-time synchronizations (`synchronize_at` / `synchronize_published_at`)
//! additionally derive source and listener velocities from position deltas and
//! apply acoustic Doppler to spatial source voices:
//! `velocity = (new_position - old_position) / elapsed_seconds` (each component
//! clamped to `+/- 1e6 m/s`), then `compute_doppler_pitch_shift` with 343 m/s
//! clamps radial speeds to `+/- 0.9 * c` and returns a factor in `[0.25, 4.0]`.
//! The mixer speed is `clamp(base_pitch * doppler, 0.25..=4.0)`; base pitch is
//! the authored/user pitch set through `set_source_pitch`, and velocities are
//! derived, never authored. Audio checkpoints persist the minimal motion
//! baseline (previous source/listener positions plus derived velocity and
//! Doppler state) so restored continuation matches uninterrupted playback;
//! legacy wires without it start with zero baseline/unit Doppler. The
//! non-elapsed `synchronize` / `synchronize_published` variants keep their
//! historical no-Doppler behavior.
//! A newly spawned source has zero source velocity, but a listener that already
//! existed and moved still contributes its own velocity. Listener identity is
//! not tracked: swapping the active listener or teleporting it between syncs is
//! positional motion from the previous listener position, bounded for that
//! frame by the velocity/Doppler clamps. Removing and re-adding a source between
//! syncs on the same owner similarly uses its previous position; a sync while
//! the source is absent clears that baseline. There is no separate teleport
//! detector. The position/listener baseline is committed only after the whole
//! apply loop succeeds: preflight failures leave state untouched, while
//! post-preflight mixer errors may leave earlier apply steps applied without
//! advancing the baseline.
//! Per-source authored filter chains from `AudioSourceSnapshot::filters`
//! (Unity-style low-pass, high-pass, distortion, echo, chorus and per-voice
//! reverb filter) are applied to the same mixer voice through
//! `Mixer::set_voice_filters` (a dedicated `set_voice_reverb_filter` setter is
//! also available). The fixed order is distortion → low-pass → high-pass →
//! chorus → echo → reverb filter on the resampled source sample, **before** the
//! spatial propagation chain (air-absorption/occlusion low-pass, ITD, head
//! shadow, pinna low-pass/notch) and before gain/bus/reverb routing, so spatial
//! and non-spatial voices share the same source timbre. Snapshot preflight
//! rejects any invalid filter chain (or rate-dependent delay-line bound) before
//! changing state; an identical chain is a no-op that preserves delay-line
//! history, while parameter changes retune the existing voice without
//! restarting it. Pausing the source freezes filter state; seeking and range
//! relocation reset it. Non-looping one-shots drain their bounded
//! echo/chorus/reverb tail before releasing capacity (looping voices carry
//! history across the loop point); the mixer checkpoint carries the optional
//! filter params/state and legacy wires restore the exact bypass.
//! Unity-style mixer groups/snapshots are applied on every sync: a grouped
//! source's voice gain is `authored gain × snapshot mixer_gain` (mute still
//! forces the voice gain to zero) and its output bus is `snapshot.output_bus`
//! (the root group's bus), re-applied through `set_voice_bus` without
//! restarting the voice. `synchronize` validates the snapshot's mixer metadata
//! (`validate_snapshot_mixer`) before changing state. The first successful
//! sync applies the selected snapshot immediately; when the selected snapshot
//! changes between syncs, affected voice gains ramp linearly over the new
//! snapshot's `transition_seconds` (`0..=5 s`, rounded to mixer frames). A
//! repeated sync with the same target leaves the in-flight ramp untouched,
//! while local gain/mute setters compose with (and update) the group product.
//! `active_mixer_snapshot` plus per-source `mixer_gain` and routed `mixer_bus`
//! travel in optional checkpoint fields (legacy wires omit them); an in-flight
//! ramp is preserved because the mixer wire carries the voice gain
//! target/remaining and the restore path reads that target back.
//! Authored source parity fields are applied on every sync: `pitch` initializes
//! the runtime base pitch (then composes with Doppler through the existing
//! `clamp(base * doppler, 0.25..=4.0)`; a local `set_source_pitch` override wins
//! until the authored pitch changes), `mute` drives the voice gain to zero while
//! the cursor keeps advancing, `rolloff_mode` selects the legacy/linear windowed
//! curve or Unity's logarithmic `near / d`, `rolloff_factor` raises that base
//! curve to a power-law exponent (default `1` keeps exact legacy bits), and
//! `min_volume`/`max_volume` clamp the distance attenuation stage before
//! spread/cone/occlusion/spatial_blend/pan (`velocity_update_mode` is metadata
//! only: Doppler velocity derivation is identical for every mode). Local
//! `set_source_rolloff_factor`/`set_source_min_volume`/`set_source_max_volume`
//! reapply the route without restarting the voice (sync applies authored
//! changes the same way); `bypass` skips only the authored
//! filter chain (spatial propagation and routing are unaffected). `priority`
//! (0..=256, lower = more important, default 128) drives deterministic
//! Unity-style voice admission against the fixed mixer voice capacity:
//! candidates are snapshot sources that already hold a live voice or need a
//! new one (new owner, changed playback identity, or a capacity-deferred
//! retry); stopped sources and completed one-shots are not candidates, so
//! their seats are free. All candidates compete in one simultaneous selection
//! (a voice just started by a `synchronize` is never stolen by a later
//! candidate in the same pass): paused candidates (explicitly paused,
//! scene-inactive, or spatial without a listener) rank after every audible
//! candidate, then priority ascends, then the newest admission order wins.
//! Paused voices are therefore free capacity and may be reclaimed regardless
//! of authored priority, a strictly better priority is never evicted, and
//! equal priorities evict the oldest source (smallest first-admission order,
//! so the newest source wins; a deferred source keeps its old order, so
//! re-syncing the same snapshot does not make it displace newer equal-priority
//! active voices and thus does not thrash). A candidate that loses is tracked
//! as deferred with no mixer voice (`deferred_sources`, `source_has_voice`,
//! `is_source_playing`, `source_voice_id`), is retried on every `synchronize`,
//! and is admitted again when a seat frees or its priority outranks an active
//! voice (priority changes on resync are re-evaluated). Stolen voices are
//! stopped through `Mixer::stop` and their source mapping is cleared before
//! the replacement starts, so later controls and checkpoint state target only
//! the new voice; `voice_evictions` counts live mixer voices stopped by
//! admission (never-admitted losers are deferred instead). A one-shot draining
//! an echo/chorus/reverb/ITD tail still holds a live candidate seat and can be
//! stolen mid-tail. Normal under-capacity synchronizations keep the legacy
//! allocation order and exact bit output; their checkpoints stay byte-identical
//! because admission order, deferred flags and the eviction counter are only
//! emitted when stealing or deferral occurred. Listener `volume` scales the
//! final mixed output after `Mixer::render` (`1.0` is the exact legacy bypass),
//! and listener `pause` returns silence without calling the mixer, so cursors,
//! ramps and filter/reverb state all freeze and resume bit-exactly. Listener
//! volume/pause and chorus `feedback`/`wet_mix_2`/`wet_mix_3` travel as
//! optional checkpoint fields (legacy wires restore `1.0`/`false` and
//! zero-valued extension defaults).
//! `AudioSource::ignore_listener_pause` (default `false`) keeps a live voice
//! advancing while the listener is paused: on a paused `render` with at least
//! one unpaused live ignoring voice, every other unpaused live voice is paused
//! in the mixer for that render only and its previous paused flag is restored
//! afterwards, so voice ids, `is_source_playing`, `source_paused`, admission
//! and checkpoints stay on the legacy state. There is no global mixer skip in
//! that path; ignoring voices render normally and the other voices freeze
//! exactly like the old pause path (cursor, gain ramps, filters, spatial
//! history). An explicit [`SceneAudioRuntime::set_source_paused`], scene
//! inactivity and the spatial-without-listener gate still pause an ignoring
//! source. Shared mixer bus gain ramps and the shared post-mix reverb advance
//! whenever an ignoring voice renders during listener pause; the next
//! unpaused render resumes into that shared state (deterministic caveat).
//! Scenes without an unpaused live ignoring voice keep the exact old pause
//! path (silence, no mixer call, no state advance).
//! `AudioSource::ignore_listener_volume` (default `false`) exempts a live
//! voice from the listener master volume. While no unpaused live source sets
//! it, `listener.volume != 1.0` keeps the exact old post-multiply of the final
//! stereo output. When one does, `Mixer::render_scaled` scales each other
//! rendered voice's dry and reverb-send contribution by the volume before the
//! shared post-mix reverb and clamp; ignoring voices keep unit scale. A wet
//! tail built from non-ignoring sources is therefore not retroactively
//! rescaled when the volume changes mid-tail; a volume of `0` still leaves
//! ignoring voices audible and silences non-ignoring dry/send contributions.
//! Neither field restarts a voice, changes a voice id, or uses RNG; both
//! travel in the `descriptor` checkpoint JSON via serde defaults and are
//! omitted when false, so legacy scene/checkpoint JSON stays byte-identical.
//! `AudioSource::reverb_zone_mix` (0..=1, default 1) scales the Voxy per-source
//! `reverb_send`: the effective mixer send is `reverb_send * reverb_zone_mix`
//! clamped to `0..=1`, and the extracted `effective_reverb_send` echoes it.
//! `bypass_reverb_zones` (default false) forces that send to `0` without
//! touching dry output or filters. `bypass_listener_effects` (default false) is
//! the listener-level umbrella: it behaves as `ignore_listener_pause` +
//! `ignore_listener_volume` + `bypass_reverb_zones` (listener pause gate,
//! listener master volume and shared reverb wet), and leaves `bypass` (the
//! source filter chain, also accepted as `bypass_effects`), spatial
//! propagation, bus/mixer gains and mute unchanged. Local
//! `set_source_reverb_zone_mix`, `set_source_bypass_reverb_zones`,
//! `set_source_bypass_listener_effects` and `set_source_reverb_send` compose
//! the same effective send without restarting voices.
//! `AudioListener::velocity_update_mode` (default `Auto`) is metadata only,
//! mirrored in the listener snapshot and checkpoint.
//! `AudioSource.rolloff_custom_curve` (up to 32 uniform anchors in `0..=1`,
//! default empty/omitted) extends `rolloff_mode: Custom`: the base distance
//! attenuation is the linear sample at
//! `t = clamp((distance - near) / (far - near), 0, 1)` with held endpoints
//! and single-anchor support, after which `rolloff_factor` raises it to the
//! power-law exponent and `min_volume`/`max_volume` clamp the distance stage
//! exactly like Legacy/Linear/Logarithmic. Every distance-stage consumer
//! shares `AudioSource::distance_attenuation` (initial sync, spatial re-routes
//! and local setters, spread/cone/occlusion/elevation/blend/pan composition);
//! `set_source_rolloff_mode` and `set_source_rolloff_custom_curve` reapply the
//! route without restarting the voice, and the authored curve travels in the
//! descriptor snapshot/checkpoint (omitted when empty, so legacy wires stay
//! byte-identical). `spatialize` / `spatialize_post_effects` (default false,
//! omitted) are metadata only: Voxy applies its analytic spatializer for a
//! nonzero spatial weight unless an enabled same-owner
//! `game.audio-hrtf-profile.v1` on the active listener selects an FIR HRTF
//! cue; there is no plug-in or post-effect spatial stage and local setters
//! change no calculation.
//! Scalar AudioSource parity fields are applied on every sync without
//! restarting voices: `pan_stereo` (-1..=1, default 0) is a final per-ear
//! balance applied after spatial routing — positive values attenuate the left
//! ear by `1 - pan`, negative values attenuate the right ear by `1 + pan`, and
//! `0` is an exact identity; it composes with gain/mute and with 3D gains,
//! ITD, head shadow and elevation ILD. `spatial_blend: Option<f32>` (0..=1,
//! default `None`) opts into a continuous 2D↔3D weight: `None` keeps the
//! legacy boolean `spatial` gate bit-exactly, while `Some(b)` (read only when
//! `spatial == true`, so a non-spatial source stays legacy 2D) blends the
//! whole 3D spatial route by `b` — per-ear gains blend from `[1.0, 1.0]`
//! toward the 3D gains (including cone, occlusion and elevation ILD), the
//! low-pass cutoff interpolates logarithmically from the Nyquist-safe spatial
//! ceiling toward the 3D cutoff (absent at `0.0`), ITD, head-shadow strength
//! and pinna notch/elevation cues scale by `b`, the pinna cutoff moves
//! logarithmically toward 20 kHz, and the Doppler amount scales by `b`.
//! `Some(1.0)` equals the legacy 3D path and `Some(0.0)` equals the legacy 2D
//! path bit-exactly, including the spatial-without-listener pause gate and
//! extraction occlusion/pinna gating (both use the effective weight).
//! `doppler_level` (0..=1, default 1) scales the derived acoustic factor as
//! `1 + level * spatial_weight * (raw - 1)`: `0` disables Doppler (multiplier
//! `1.0`) and `1` keeps the raw factor bit-exactly. These three fields travel
//! in the existing `descriptor` checkpoint JSON (serde defaults on old wires).
//! `spread` (0..=360 degrees, default 0) is the Unity-style stereo spread: it
//! power-averages the equal-power azimuthal gain pair over virtual azimuths
//! spanning `azimuth ± spread / 2` (effective lateral pan
//! `p · sinc(spread / 2)` in radians), widening the image monotonically from
//! the exact legacy point source at `0` to the equal-level diffuse pair at
//! `360`. Spread is applied to the full-3D gains before the `spatial_blend`
//! interpolation and before `pan_stereo`, is ignored on the 2D route, and
//! composes with rolloff, cone, occlusion and elevation ILD; ITD, head-shadow,
//! pinna cues and Doppler remain those of the actual source azimuth. The four
//! fields travel in the existing `descriptor` checkpoint JSON (serde
//! defaults on old wires: `0.0`, `None`, `0.0`, `1.0`); saved
//! ITD/head-shadow/pinna/Doppler state is validated against the effective
//! blend weight and Doppler level on restore.
//!
//! `game.audio-hrtf-profile.v1` (optional, same owner as the active
//! `AudioListener`) is the measured-style HRTF path: the snapshot carries the
//! direction selection per spatial source (`AudioSourceSnapshot::hrtf`,
//! great-circle distance, lowest-index ties) plus the listener profile.
//! `AudioHrtfProfileElement::interpolate` defaults false and keeps the exact
//! round-46 nearest-direction selection; true blends the two nearest directions
//! by linear angular proximity (`w_near = d_far / (d_near + d_far)`, equal
//! distances 0.5/0.5, exact hits/single-direction/duplicate zero-distance use
//! the lowest-index nearest direction alone), zero-padding differing per-ear
//! tap lengths before the componentwise blend. For each source the runtime
//! installs
//! `blend_hrtf_raw_taps(raw, spatial_weight)` (`w * tap`, first tap += `1 - w`);
//! at weight above zero the FIR convolves the mono `(L+R)/2` mix and replaces
//! the analytic azimuth gain pair, elevation ILD, spread, ITD, head-shadow and
//! pinna/notch cues (uniform distance × cone × occlusion gain; `pan_stereo`,
//! gain/bus, reverb send, Doppler and the spatial low-pass remain). Direction /
//! profile changes retune taps without restarting the voice; `spatial_blend:
//! Some(0.0)` keeps the exact legacy 2D route and scenes without a profile are
//! bit-identical. Checkpoints store the effective per-voice taps plus bounded
//! mono FIR history in the optional mixer-wire `hrtf_*` fields (legacy wires
//! restore the analytic path); the direction index and weights return on the
//! next sync. Runtime getters: `source_hrtf_direction`,
//! `source_hrtf_blend` and `source_hrtf_direction_weights`.
//!
//! `AudioSource::play_on_awake` (Unity `playOnAwake`, default `true`) and the
//! explicit [`SceneAudioRuntime::play_source`] / `stop_source` controls live in
//! `audio_runtime/playback.rs`. A default-awake source auto-starts on its first
//! sync bit-identically to the legacy path; `play_on_awake: false` sources are
//! resolved/validated but take no voice seat and are not deferred until an
//! explicit `play_source` or a later `false`→`true` sync. Each source carries a
//! `Playing`/`Stopped` intent plus a `started` bit, so a deferred retry,
//! explicitly stopped source, consumed one-shot and never-woken source remain
//! distinct even without a live voice. `play_source` restarts a live voice,
//! starts a stopped/completed one from a pending seek or the playable start,
//! reuses the resolved container selection rules and runs the same priority
//! admission/stealing as sync. Checkpoints add an optional per-source
//! `playback` wire only when the state cannot be derived from the legacy wire;
//! legacy JSON stays byte-identical.
//!
//! `game.audio-random-container.v1` playback lives in
//! `audio_runtime/variants.rs`: a container source keeps its ordered resolved
//! variant clips and deterministic selection state, selects only at a new
//! playback start or loop wrap, installs the next clip at the exact loop
//! boundary via the mixer wrap counter, and checkpoints its optional
//! `container` state. Legacy sources without a container keep the original
//! single-asset path bit-for-bit (`variants: None`).
//!
//! Runtime mixer controls live in `mixer_controls`: `set_mixer_snapshot`
//! selects any active snapshot without a sync (reusing the authored linear
//! transition ramp, optionally overridden by an explicit bounded duration) and
//! `set_mixer_group_gain` (plus `ramp_mixer_group_gain` /
//! `fade_mixer_group_gain`) installs a multiplicative runtime group trim on top
//! of the selected snapshot's absolute group gain; `reset_mixer_runtime_overrides`
//! clears both. Runtime snapshot overrides persist while the authored selector
//! is unchanged and are cleared by an authored selector change; group trims
//! persist across snapshot changes. No control restarts a voice. The last-sync
//! group/snapshot model is stored on the runtime and exposed by
//! `mixer_group_*` / `mixer_snapshot_*` getters; checkpoints carry the model and
//! active overrides in an optional `mixer_runtime` wire (absent for legacy and
//! override-free checkpoints, which stay byte-identical).
//!
//! Sidechain ducking (`game.audio-mixer-duck.v1`, state in `ducking`) carries
//! active duck definitions in `SceneAudioSnapshot::mixer_ducks`. On every sync
//! the runtime derives source-group activity from the post-sync voices: a
//! source group is active when at least one audible voice (live mixer voice,
//! not paused by the sync gate, not authored-muted, routed to the source group
//! or one of its descendants) exists. Each duck has a normalized linear
//! envelope `level` in `0..=1` advanced by `elapsed_seconds` from
//! `synchronize_at` / `synchronize_published_at` (the non-elapsed variants use
//! `dt = 0`): active moves toward `1` at `1 / attack_seconds`, inactive toward
//! `0` at `1 / release_seconds`, both saturating and both immediate at zero
//! duration. The factor `1 - amount * level` multiplies the target group's
//! effective gain after the authored gain, snapshot override and runtime trim
//! (`effective = base * trim * product(duck factors)`) and is inherited by
//! the target's descendants through the chain product; multiple ducks on one
//! target multiply and the source group is untouched. Ducking never restarts
//! or reroutes a voice and activity is read from the post-sync voice state, so
//! no ducking feedback loop is possible. Getters: `mixer_duck_names`,
//! `mixer_duck_factor`, `mixer_duck_active` (last sync's source-group
//! activity), `mixer_duck_level`, `mixer_duck_group_factor`,
//! `mixer_duck_source_group`, `mixer_duck_target_group` and
//! `mixer_duck_amount`. The per-duck definitions, envelope levels and activity
//! flags travel in the optional `mixer_runtime` checkpoint wire (the wire is
//! emitted for ducks even without runtime overrides; legacy and duck-free
//! wires stay byte-identical) and are validated on restore.
//! Procedural `game.audio-sample-provider.v1` sources carry their validated
//! provider descriptor on the snapshot and synthesize their clip at
//! synchronization (no host resolver or revision call), then follow the exact
//! normal clip path; any provider field change restarts like an asset revision.
//! Microphone `game.audio-microphone.v1` sources follow the same normal clip
//! path with a transient, host-pushed PCM ring buffer: see
//! [`crate::audio_scene::microphone`] and
//! [`SceneAudioRuntime::push_microphone_pcm`] for the live-loopback rules,
//! publication restarts and checkpoint treatment.
use crate::GameplayError;
use crate::audio_scene::{
    AUDIO_SOURCE_ROLLOFF_FACTOR_MAX, AUDIO_SOURCE_ROLLOFF_FACTOR_MIN, AUDIO_SOURCE_SPREAD_MAX,
    AUDIO_SOURCE_SPREAD_MIN, AudioRange, AudioRolloffMode, HrtfDirectionBlend, blend_hrtf_raw_taps,
    rolloff_custom_curve_valid, validate_snapshot_mixer,
};
use crate::{
    AudioCone, AudioListenerSnapshot, AudioMicrophoneElement, AudioSampleProviderElement,
    AudioSource, AudioSourceSnapshot, AudioVelocityUpdateMode, PinnaCue, SceneAudioSnapshot,
    compute_doppler_pitch_shift,
};
use std::collections::{HashMap, HashSet};
use voxy_audio::{
    AudioError, Clip, HrtfTaps, MAX_INTERAURAL_DELAY_SECONDS, Mixer, ReverbSettings, VoiceId,
    VoiceRange, air_absorption_lowpass_cutoff_hz_at, directional_cone_gain,
    occlusion_muffle_cutoff_hz,
};
use voxy_scene::NodeId;

mod ducking;
mod helpers;
mod introspection;
mod microphone;
mod mixer_controls;
mod playback;
mod source_controls;
mod variants;
use helpers::*;
use mixer_controls::{MixerRuntimeModel, mixer_frames_for_seconds};
use playback::PlaybackState;
use variants::VariantState;

#[cfg(test)]
mod ducking_tests;
#[cfg(test)]
mod hrtf_tests;
#[cfg(test)]
mod listener_ignore_tests;
#[cfg(test)]
mod microphone_tests;
#[cfg(test)]
mod mixer_group_tests;
#[cfg(test)]
mod mixer_runtime_tests;
#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod reverb_zone_flags_tests;
#[cfg(test)]
mod sample_provider_tests;
#[cfg(test)]
mod variant_tests;
#[cfg(test)]
mod voice_stealing_tests;

#[derive(Debug)]
struct SourceVoice {
    descriptor: AudioSource,
    /// Validated procedural provider from the snapshot; `None` for asset sources.
    sample_provider: Option<AudioSampleProviderElement>,
    /// Validated microphone descriptor from the snapshot; `None` for other sources.
    microphone: Option<AudioMicrophoneElement>,
    /// Last stream revision used to build this voice's microphone clip (`0` for
    /// non-microphone sources and after a checkpoint restore).
    microphone_revision: u64,
    voice: Option<VoiceId>,
    revision: u64,
    paused_override: bool,
    /// Playback intent (`Playing` = live voice or capacity-deferred queue entry;
    /// `Stopped` = explicit stop, never woken, or consumed one-shot). Distinct
    /// from voice existence so a `play_on_awake: false` source is silent without
    /// being deferred and an explicit stop is not retried by synchronization.
    playback: PlaybackState,
    /// Whether playback has ever started for this owner (`play_on_awake` woke it
    /// or `play_source` was called). Retained across stop/completion so a
    /// never-started `play_on_awake: false` source stays silent on a new
    /// publication, while an explicitly started one restarts like legacy.
    started: bool,
    /// Scene activity from the latest snapshot: inactive sources start paused
    /// (still holding a seat when auto-admitted) and `play_source` honours it.
    active: bool,
    /// Resolved clip retained for `play_source`, which has no snapshot resolver.
    /// For a random container the selected variant clip from `variants` is
    /// authoritative; this mirrors it and backs legacy single-asset sources.
    clip: Option<Clip>,
    /// Applied authored filter chain (after `bypass`); re-applied when
    /// `play_source` creates a new voice.
    filters: voxy_audio::AudioFilterSettings,
    occlusion_gain: f32,
    forward: Option<[f32; 3]>,
    cone: Option<AudioCone>,
    cone_gain: f32,
    /// Derived front/back + elevation pinna cue (`None` = level front/head
    /// bypass, non-spatial, listenerless or coincident).
    pinna: Option<PinnaCue>,
    /// Whether the restored cue carries the extended notch/elevation fields
    /// (new wires). Legacy cutoff-only checkpoints keep writing cutoff-only
    /// wires until the next sync or local geometry setter re-derives all cues.
    pinna_extended: bool,
    /// Authored/user pitch; checkpointed instead of the Doppler-multiplied speed.
    base_pitch: f32,
    /// Last Doppler multiplier (`1.0` without an elapsed-time sync or motion).
    doppler_pitch: f32,
    /// Derived world-space velocity in m/s; zero for the first/invalid/spawn sync.
    velocity: [f32; 3],
    /// Applied playable clip sub-range in absolute clip seconds (`None` for
    /// unrestricted legacy full-clip playback); re-applied from snapshots when
    /// the authored `AudioRange` descriptor changes.
    range: Option<VoiceRange>,
    /// Frame count of the clip currently backing this source voice (`0` when no
    /// voice is known, e.g. a restored stopped source); used for range
    /// preflight validation without re-resolving the clip.
    clip_frames: usize,
    /// Absolute clip sample-frame target remembered while the source has no
    /// live mixer voice (stopped, capacity-deferred, completed one-shot or
    /// stale released voice). Applied to the next started voice instead of its
    /// playable start, then cleared; `None` for legacy/no-pending states so
    /// unchanged paths and checkpoint JSON stay untouched.
    pending_seek: Option<u64>,
    /// Mixer-group chain product from the latest sync snapshot (`1.0` for
    /// legacy sources without a `mixer_group`; includes the selected snapshot's
    /// overrides). The effective linear source gain is `descriptor.gain *
    /// mixer_gain`; mute still forces the voice gain to zero.
    mixer_gain: f32,
    /// Effective output bus from the latest snapshot: the root group's bus for
    /// grouped sources, otherwise `descriptor.bus`.
    output_bus: u16,
    /// Target voice gain last applied or scheduled (authored gain × mixer_gain,
    /// or `0.0` while muted). A repeated sync with the same target leaves an
    /// in-flight snapshot transition ramp untouched instead of zeroing it.
    voice_gain_target: f32,
    /// Waiting for a voice seat after priority admission rejected or evicted
    /// this source. Deferred sources are retried on every `synchronize` (and
    /// can be admitted into a free seat or by outranking an active voice);
    /// consumed one-shots and explicitly stopped sources are *not* deferred
    /// and stay silent until their playback identity changes.
    deferred: bool,
    /// Monotonic admission order assigned the first time the source owner is
    /// seen and retained across resyncs, replacements and steals. Larger values
    /// are newer and win equal-priority ties; the oldest order is evicted
    /// first. Persisted by checkpoints only when stealing/deferral is active,
    /// so legacy no-steal checkpoint JSON stays byte-identical.
    admission_order: u64,
    /// AudioRandomContainer playback state (resolved variant clips, selected
    /// index, seeded RNG, consumed loop wraps); `None` for legacy single-asset
    /// sources so their playback path stays bit-identical.
    variants: Option<VariantState>,
    /// Effective HRTF taps last intended for this source after the
    /// `spatial_blend` crossfade (`None` = analytic cue path, weight zero or no
    /// listener profile cue).
    hrtf: Option<HrtfTaps>,
    /// Raw selected profile taps from the latest snapshot before the
    /// `spatial_blend` crossfade; kept while the weight is zero so a local
    /// `set_source_spatial(true)` can re-enable HRTF. `None` after a checkpoint
    /// restore until the next synchronize re-selects the profile.
    hrtf_raw: Option<HrtfTaps>,
    /// Nearest-two direction selection and angular-proximity weights from the
    /// latest snapshot; `None` when no profile cue matched or after restore
    /// until the next sync.
    hrtf_blend: Option<HrtfDirectionBlend>,
}

/// HRTF state prepared for one synchronize pass: the raw selected profile
/// taps (already direction-blended when `interpolate` is true), the effective
/// weight-crossfaded taps to install now, and the matched direction selection.
#[derive(Clone, Debug)]
struct PreparedHrtf {
    raw: HrtfTaps,
    effective: Option<HrtfTaps>,
    blend: HrtfDirectionBlend,
}

/// Builds the HRTF state for one snapshot source at its effective spatial
/// weight. A selected cue is always retained raw; the effective taps are the
/// weight-crossfaded pair (absent for weight zero, where the 2D route runs).
fn prepared_hrtf(
    source: &AudioSourceSnapshot,
    weight: f32,
) -> Result<Option<PreparedHrtf>, GameplayError> {
    let Some(cue) = source.hrtf.as_ref() else {
        return Ok(None);
    };
    let raw = HrtfTaps::new(cue.left_taps.clone(), cue.right_taps.clone())?;
    let effective = if weight > 0.0 {
        Some(blend_hrtf_raw_taps(raw.left(), raw.right(), weight)?)
    } else {
        None
    };
    Ok(Some(PreparedHrtf {
        raw,
        effective,
        blend: cue.blend(),
    }))
}

#[derive(Debug)]
pub struct SceneAudioRuntime {
    mixer: Mixer,
    sources: HashMap<NodeId, SourceVoice>,
    rate: u32,
    capacity: usize,
    buses: usize,
    authored_buses: HashSet<usize>,
    listener: Option<AudioListenerSnapshot>,
    positions: HashMap<NodeId, [f32; 3]>,
    listener_velocity: [f32; 3],
    /// Snapshot name currently selected: the runtime snapshot override when one
    /// is active, otherwise the authored selector from the last sync (`None` =
    /// authored group gains with no snapshot override).
    active_mixer_snapshot: Option<String>,
    /// Last-sync mixer group/snapshot model plus the runtime snapshot override
    /// and multiplicative group gain trims (see `mixer_controls`), including
    /// the sidechain duck definitions and envelope state (see `ducking`).
    mixer_runtime: MixerRuntimeModel,
    /// False until the first successful sync; the first sync applies the
    /// selected snapshot immediately and later selection changes ramp.
    mixer_initialized: bool,
    /// Next `SourceVoice::admission_order`; strictly monotonic (saturating).
    next_admission_order: u64,
    /// Number of live mixer voices stopped by priority admission (stolen).
    /// Rejected candidates that never held a voice are tracked by
    /// `SourceVoice::deferred` but do not increment this counter.
    voice_evictions: u64,
    /// Transient host-pushed PCM ring buffers keyed by microphone owner. Never
    /// checkpointed; restore starts with an empty map (silent microphones).
    microphones: HashMap<NodeId, microphone::MicrophoneBuffer>,
}
impl SceneAudioRuntime {
    /// # Errors
    /// Rejects invalid mixer limits.
    pub fn new(rate: u32, capacity: usize, buses: usize) -> Result<Self, AudioError> {
        Ok(Self {
            mixer: Mixer::new(rate, capacity, buses)?,
            sources: HashMap::new(),
            rate,
            capacity,
            buses,
            authored_buses: HashSet::new(),
            listener: None,
            positions: HashMap::new(),
            listener_velocity: [0.0; 3],
            active_mixer_snapshot: None,
            mixer_runtime: MixerRuntimeModel::default(),
            mixer_initialized: false,
            next_admission_order: 1,
            voice_evictions: 0,
            microphones: HashMap::new(),
        })
    }
    /// Reconciles scene owners against existing voices. Resolution and geometry
    /// validation finish before changing playback, preserving last-good voices on
    /// asset errors. Completed one-shot sources remain consumed until removed or
    /// their playback identity (asset/bus/looping) changes.
    /// # Errors
    /// Rejects invalid snapshots, missing/mismatched clips or mixer errors.
    pub fn synchronize(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        resolve: impl FnMut(&str) -> Result<Clip, GameplayError>,
    ) -> Result<(), GameplayError> {
        self.synchronize_published(snapshot, |_| Ok(0), resolve)
    }
    /// Elapsed-time variant of [`Self::synchronize`] with acoustic Doppler.
    ///
    /// `elapsed_seconds` is the wall/simulation time since the previous
    /// successful synchronization. For each source and listener that existed at
    /// that previous synchronization, the derived velocity is `(new - old) /
    /// elapsed_seconds` in world m/s; components are clamped to `+/- 1e6 m/s` so
    /// teleports saturate instead of overflowing. Spatial sources with a listener
    /// then use
    /// `compute_doppler_pitch_shift(source_pos, source_vel, listener_pos,
    /// listener_vel, 343.0)`; the helper clamps radial speeds to `+/- 0.9c` and
    /// returns a factor in `[0.25, 4.0]`. The effective mixer speed is
    /// `clamp(base_pitch * doppler, 0.25..=4.0)`. The raw factor is then
    /// scaled by the authored `doppler_level` and effective spatial weight:
    /// `1 + level * weight * (raw - 1)` (`level == 1`, `weight == 1` keeps the
    /// raw factor bit-exactly; `level == 0` or a 2D weight yields `1.0`).
    ///
    /// First synchronization produces zero source/listener velocities and unit
    /// Doppler. A newly spawned source (no previous position) has zero source
    /// velocity; a listener that existed previously still contributes its derived
    /// velocity. Missing listener, non-spatial sources, and zero/negative/
    /// nonfinite `elapsed_seconds` produce unit Doppler (zero derived velocities
    /// for invalid elapsed time). There is no separate teleport detector: large
    /// position jumps over short intervals saturate at the velocity/Doppler
    /// bounds.
    ///
    /// The previous-position/listener baseline is committed only after the whole
    /// apply loop succeeds. Preflight/validation failures leave the baseline,
    /// listener and voices untouched; a post-preflight mixer apply error may
    /// leave earlier apply steps applied, but never advances the baseline.
    /// Velocity is derived, never authored; [`SceneAudioCheckpoint`] persists the
    /// minimal motion baseline and derived Doppler state so restored continuation
    /// matches uninterrupted playback (legacy wires without it start at zero
    /// baseline/unit Doppler).
    ///
    /// Listener identity is not tracked: swapping the active listener or
    /// teleporting it between syncs is treated as positional motion from the
    /// previous listener position, clamped for that frame by the velocity/Doppler
    /// bounds. Removing and re-adding a source between syncs on the same owner
    /// likewise uses its previous position; a sync while the source is absent
    /// clears that baseline so the re-added source starts with zero velocity.
    /// # Errors
    /// Same as [`Self::synchronize`].
    pub fn synchronize_at(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        elapsed_seconds: f64,
        resolve: impl FnMut(&str) -> Result<Clip, GameplayError>,
    ) -> Result<(), GameplayError> {
        self.synchronize_published_at(snapshot, elapsed_seconds, |_| Ok(0), resolve)
    }
    /// Uses immutable publication revisions from the caller's existing asset owner.
    /// A changed revision restarts the source with the newly published clip. Gain,
    /// motion and activity changes keep the cursor; completed one-shots restart
    /// only for a new publication or playback identity. Spatial sources with a
    /// listener apply the snapshot's cone gain and combined static/voxel occlusion gain,
    /// and retune the combined air-absorption and occlusion-muffle low-pass from
    /// the snapshot geometry. Cone and occlusion changes are derived here from
    /// the snapshot and never restart voices.
    ///
    /// This is the non-Doppler variant: it behaves like the historical
    /// implementation, resetting the Doppler multiplier to `1.0` and setting the
    /// effective speed to each source's base pitch. It still records current
    /// positions/listener as the baseline for a subsequent elapsed-time sync.
    /// # Errors
    /// Publication lookup and clip/geometry errors preserve all existing voices.
    pub fn synchronize_published(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        revision: impl FnMut(&str) -> Result<u64, GameplayError>,
        resolve: impl FnMut(&str) -> Result<Clip, GameplayError>,
    ) -> Result<(), GameplayError> {
        self.synchronize_published_inner(snapshot, None, revision, resolve)
    }
    /// Elapsed-time variant of [`Self::synchronize_published`] with acoustic
    /// Doppler. See [`Self::synchronize_at`] for velocity derivation, formula,
    /// bounds and invalid-time semantics.
    /// # Errors
    /// Same as [`Self::synchronize_published`].
    pub fn synchronize_published_at(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        elapsed_seconds: f64,
        revision: impl FnMut(&str) -> Result<u64, GameplayError>,
        resolve: impl FnMut(&str) -> Result<Clip, GameplayError>,
    ) -> Result<(), GameplayError> {
        self.synchronize_published_inner(snapshot, Some(elapsed_seconds), revision, resolve)
    }
    #[expect(
        clippy::too_many_lines,
        reason = "atomic pre-flight and apply ordering across sources, buses, cone/occlusion, Doppler and reverb"
    )]
    fn synchronize_published_inner(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        elapsed_seconds: Option<f64>,
        mut revision: impl FnMut(&str) -> Result<u64, GameplayError>,
        mut resolve: impl FnMut(&str) -> Result<Clip, GameplayError>,
    ) -> Result<(), GameplayError> {
        validate_snapshot_reverb(snapshot.reverb, self.rate)?;
        if snapshot.listener.is_some_and(|listener| !listener.valid()) {
            return Err("invalid audio listener".into());
        }
        let speed_of_sound_m_s = snapshot
            .listener
            .map_or(DOPPLER_SPEED_OF_SOUND_M_S, |listener| {
                crate::atmospheric_speed_of_sound_m_s(listener.temperature_c)
            });
        let previous_listener = self.listener;
        let valid_elapsed = elapsed_seconds.filter(|dt| dt.is_finite() && *dt > 0.0);
        let listener_velocity = match (valid_elapsed, previous_listener, snapshot.listener) {
            (Some(dt), Some(old), Some(new)) => derive_velocity(old.position, new.position, dt),
            _ => [0.0; 3],
        };
        let authored_buses = self.validate_buses(snapshot)?;
        validate_snapshot_mixer(snapshot)?;
        let authored_snapshot = snapshot
            .mixer_selection
            .as_ref()
            .map(|selection| selection.snapshot.clone());
        let mut next_mixer = self.next_mixer_runtime_model(snapshot, authored_snapshot.as_deref());
        let selected_snapshot = next_mixer.selected_snapshot_name().map(str::to_owned);
        let snapshot_changed = self.mixer_initialized
            && selected_snapshot.as_deref() != self.active_mixer_snapshot.as_deref();
        let transition_frames = if snapshot_changed {
            next_mixer.selected_snapshot().map_or(0, |selection| {
                mixer_frames_for_seconds(selection.transition_seconds, self.rate)
            })
        } else {
            0
        };
        // A one-shot whose voice ended since the previous sync is `Stopped`
        // intent, not a deferred retry: refresh before deriving transitions.
        self.refresh_completed_sources();
        let mut owners = HashSet::new();
        let mut prepared = Vec::with_capacity(snapshot.sources.len());
        for (ordinal, source) in snapshot.sources.iter().enumerate() {
            let d = &source.descriptor;
            if !owners.insert(source.owner)
                || !d.valid_with_clip_source(
                    source.sample_provider.is_some() || source.microphone.is_some(),
                )
                || source.sample_provider.is_some_and(|provider| {
                    !provider.valid_for_clip() || source.random_container.is_some()
                })
                || !microphone::valid_source(source)
                || source.cone.is_some_and(|cone| !cone.valid())
                || !source.occlusion_gain.is_finite()
                || !(0.0..=1.0).contains(&source.occlusion_gain)
                || !source.reverb_send.is_finite()
                || !(0.0..=1.0).contains(&source.reverb_send)
                || !source.effective_reverb_send.is_finite()
                || !(0.0..=1.0).contains(&source.effective_reverb_send)
                || source.effective_reverb_send.to_bits()
                    != source.descriptor.effective_reverb_send().to_bits()
                || !source.mixer_gain.is_finite()
                || !(0.0..=1.0).contains(&source.mixer_gain)
                || usize::from(d.bus) >= self.buses
                || usize::from(source.output_bus) >= self.buses
            {
                return Err("invalid or duplicate scene audio source".into());
            }
            if source.range.is_some_and(|range| !range.valid()) {
                return Err("invalid scene audio range".into());
            }
            if !source.filters.valid_for_rate(self.rate) {
                return Err("invalid scene audio filters".into());
            }
            let playback_assets = variants::playback_assets_for(source)?;
            let container = source.random_container.as_ref();
            let old_entry = self.sources.get(&source.owner);
            let (mic_revision, mic_has_pcm) = microphone::buffer_state(&self.microphones, source);
            // A provider's identity is its full descriptor; a container's is
            // its asset list and seed; a legacy source's stays its single
            // authored asset (the provider overrides the asset).
            let identity_changed =
                old_entry.is_some_and(|old| match (old.sample_provider, source.sample_provider) {
                    (Some(old_provider), Some(provider)) => old_provider != provider,
                    (None, None) => match (old.variants.as_ref(), container) {
                        (Some(state), Some(container)) => {
                            state.assets != container.assets || state.seed != container.seed
                        }
                        (None, None) => old.microphone.is_none() && old.descriptor.asset != d.asset,
                        _ => true,
                    },
                    _ => true,
                });
            let curve_cutoff_hz = custom_lowpass_cutoff_hz(
                &source.filters,
                snapshot.listener,
                Some(source.position),
                d,
            );
            let hrtf = prepared_hrtf(source, d.spatial_weight())?;
            let hrtf_active = hrtf.as_ref().is_some_and(|hrtf| hrtf.effective.is_some());
            let (gains, lowpass, cone_gain, itd, head_shadow, pinna) =
                spatial_route(SpatialRouteInput {
                    listener: snapshot.listener,
                    position: Some(source.position),
                    forward: source.forward,
                    cone: source.cone,
                    descriptor: d,
                    occlusion_gain: source.occlusion_gain,
                    rate: self.rate,
                    custom_lowpass_cutoff_hz: curve_cutoff_hz,
                    hrtf: hrtf_active,
                })?;
            let source_velocity = match (valid_elapsed, self.positions.get(&source.owner).copied())
            {
                (Some(dt), Some(old_position)) => {
                    derive_velocity(old_position, source.position, dt)
                }
                _ => [0.0; 3],
            };
            let raw_doppler = if d.spatial {
                snapshot.listener.map_or(1.0, |listener| {
                    compute_doppler_pitch_shift(
                        source.position,
                        source_velocity,
                        listener.position,
                        listener_velocity,
                        speed_of_sound_m_s,
                    )
                })
            } else {
                1.0
            };
            let doppler_pitch =
                scale_doppler_pitch(raw_doppler, d.doppler_level, d.spatial_weight());
            // Provider content revisions are descriptor hashes; container
            // sources aggregate every variant's publication revision; legacy
            // sources keep the exact single-asset revision call.
            let published_revision = if let Some(microphone) = &source.microphone {
                microphone.content_revision()
            } else if let Some(provider) = &source.sample_provider {
                provider.content_revision()
            } else if container.is_some() {
                variants::aggregate_revision(&playback_assets, &mut revision)?
            } else {
                revision(&d.asset)?
            };
            // Legacy (ungrouped) authored bus changes keep the historical
            // restart semantics. Group-routed bus changes are re-applied in
            // place via `set_voice_bus` below so a mixer group/snapshot switch
            // never restarts the voice.
            let descriptor_restart = old_entry.is_some_and(|old| {
                old.revision != published_revision
                    || old.microphone != source.microphone
                    || old.microphone_revision != mic_revision
                    || old.descriptor.looping != d.looping
                    || identity_changed
                    || (d.mixer_group.is_none()
                        && old.descriptor.mixer_group.is_none()
                        && old.descriptor.bus != d.bus)
            });
            // `play_on_awake` is an awake switch: a false→true authored change
            // starts a silent source on a later sync, while leaving it alone
            // once it is already playing. A never-started `play_on_awake: false`
            // source also ignores descriptor revisions (new publication) until
            // explicitly played; sources that have started keep the historical
            // revision/looping/bus restart semantics, including after Stop.
            let awake_transition = old_entry.is_some_and(|old| {
                !old.descriptor.play_on_awake
                    && d.play_on_awake
                    && old.playback == PlaybackState::Stopped
            });
            let has_playable_pcm = source.microphone.is_none() || mic_has_pcm;
            let should_start = has_playable_pcm
                && match old_entry {
                    None => d.play_on_awake,
                    Some(old) if old.playback.is_playing() => true,
                    Some(old) => awake_transition || (descriptor_restart && old.started),
                };
            // A deferred retry, a wake, a descriptor restart or a first sync
            // re-resolves the clip and rebuilds the entry. A stopped source
            // still resolves on first sync and descriptor changes so its stored
            // clip/variant state follows the scene even though it stays silent.
            let reload =
                old_entry.is_none_or(|old| old.deferred) || descriptor_restart || awake_transition;
            let needs_new = reload && should_start;
            let next_state = if should_start {
                PlaybackState::Playing
            } else {
                PlaybackState::Stopped
            };
            let next_started = old_entry.is_some_and(|old| old.started) || d.play_on_awake;
            let mut variant_state = None;
            let clip = if reload {
                if let Some(microphone) = &source.microphone {
                    microphone::clip_for(
                        microphone,
                        self.microphones.get(&source.owner),
                        self.rate,
                    )?
                } else if let Some(provider) = &source.sample_provider {
                    Some(provider.synthesize_at_rate(self.rate)?)
                } else if let Some(container) = container {
                    let clips = variants::resolve_clips(&playback_assets, &mut resolve, self.rate)?;
                    let state = match old_entry.and_then(|old| old.variants.as_ref()) {
                        Some(old_state) if !identity_changed => old_state.restarted(
                            container,
                            clips,
                            old_entry.is_some_and(|old| old.started && !old.deferred),
                        ),
                        _ => VariantState::start(container, clips, ordinal),
                    };
                    let selected = state.clips[state.selected].clone();
                    variant_state = Some(state);
                    Some(selected)
                } else {
                    let clip = resolve(&d.asset)?;
                    if clip.sample_rate() != self.rate {
                        return Err("scene audio clip sample rate mismatch".into());
                    }
                    Some(clip)
                }
            } else {
                None
            };
            let existing_frames = self
                .sources
                .get(&source.owner)
                .map_or(0, |old| old.clip_frames);
            let clip_frames = clip.as_ref().map_or(existing_frames, Clip::frame_count);
            if let Some(range) = source.range {
                let voice_range = range.to_voice_range();
                let range_state = variant_state.as_ref().or_else(|| {
                    (!reload && container.is_some())
                        .then(|| old_entry.and_then(|old| old.variants.as_ref()))
                        .flatten()
                });
                let valid = match range_state {
                    Some(state) => state.clips.iter().all(|clip| {
                        voice_range
                            .frame_bounds(self.rate, clip.frame_count())
                            .is_ok()
                    }),
                    None => {
                        clip_frames == 0 || voice_range.frame_bounds(self.rate, clip_frames).is_ok()
                    }
                };
                if !valid {
                    return Err("scene audio range exceeds clip duration".into());
                }
            }
            prepared.push(PreparedSource {
                source,
                gains,
                lowpass,
                custom_lowpass_cutoff_hz: curve_cutoff_hz,
                cone_gain,
                itd,
                head_shadow,
                pinna,
                hrtf,
                clip,
                published_revision,
                source_velocity,
                doppler_pitch,
                variant_state,
                microphone_revision: mic_revision,
                mixer_gain: next_mixer.source_chain_gain(d.mixer_group.as_deref()),
                needs_new,
                next_state,
                next_started,
            });
        }
        self.apply_buses(snapshot, authored_buses)?;
        self.remove_absent_sources(&owners)?;
        self.mixer.set_reverb(snapshot.reverb)?;
        // Priority-based voice admission. Candidates are snapshot sources that
        // already hold a live mixer voice or need a new one (first start,
        // replacement, or retry of a capacity-deferred source). Stopped sources
        // and completed one-shots are not candidates: their slots count as
        // free. All candidates compete in one simultaneous selection, so a
        // voice selected here cannot be stolen by a later source in the same
        // sync (and no merely-just-started voice is transiently evicted).
        //
        // Victim order (worst first): paused/non-audible candidates are
        // reclaimed before any audible candidate regardless of authored
        // priority; otherwise the largest priority number (least important)
        // loses; equal priorities evict the oldest admission order (smallest
        // `admission_order`), i.e. the newest source wins. A strictly higher
        // (smaller-numbered) priority is never evicted.
        let mut admission_orders = HashMap::with_capacity(prepared.len());
        let mut next_admission_order = self.next_admission_order;
        for prepared_source in &prepared {
            let owner = prepared_source.source.owner;
            let order = if let Some(old) = self.sources.get(&owner) {
                old.admission_order
            } else {
                let order = next_admission_order;
                next_admission_order = next_admission_order.saturating_add(1);
                order
            };
            admission_orders.insert(owner, order);
        }
        let mut candidates: Vec<(NodeId, bool, u16, u64, bool)> = Vec::new();
        for prepared_source in &prepared {
            let source = prepared_source.source;
            let needs_new = prepared_source.needs_new;
            let entry = self.sources.get(&source.owner);
            let live = entry
                .and_then(|entry| entry.voice)
                .is_some_and(|voice| self.mixer.voice_time(voice).is_some());
            let paused = entry.is_some_and(|entry| entry.paused_override)
                || !source.active
                || (source.descriptor.spatial_weight() > 0.0 && snapshot.listener.is_none());
            if needs_new || live {
                candidates.push((
                    source.owner,
                    paused,
                    source.descriptor.priority,
                    admission_orders[&source.owner],
                    needs_new,
                ));
            }
        }
        let mut admitted_owners = HashSet::new();
        if candidates.len() > self.capacity {
            let mut ranked = candidates.clone();
            ranked.sort_by(|a, b| {
                a.1.cmp(&b.1)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| b.3.cmp(&a.3))
                    .then_with(|| a.0.cmp(&b.0))
            });
            let selected: HashSet<NodeId> = ranked
                .into_iter()
                .take(self.capacity)
                .map(|candidate| candidate.0)
                .collect();
            let mut stopped_voices = Vec::new();
            for &(owner, _, _, _, needs_new) in &candidates {
                if selected.contains(&owner) {
                    if needs_new {
                        admitted_owners.insert(owner);
                    }
                    continue;
                }
                let Some(entry) = self.sources.get_mut(&owner) else {
                    continue;
                };
                entry.deferred = true;
                if let Some(voice) = entry.voice.take()
                    && self.mixer.voice_time(voice).is_some()
                {
                    stopped_voices.push(voice);
                }
            }
            for voice in stopped_voices {
                self.stop_voice(Some(voice))?;
                self.voice_evictions = self.voice_evictions.saturating_add(1);
            }
        } else {
            for &(owner, _, _, _, needs_new) in &candidates {
                if needs_new {
                    admitted_owners.insert(owner);
                }
            }
        }
        self.next_admission_order = next_admission_order;
        // Sidechain ducking: evaluate source-group activity from the post-sync
        // voice state, advance each envelope by the synchronize elapsed time and
        // recompute the group chain gains with the new duck factors.
        let active_duck_sources: Vec<Option<&str>> = prepared
            .iter()
            .filter_map(|prepared_source| {
                let source = prepared_source.source;
                let live = if prepared_source.clip.is_some() {
                    // `clip.is_some()` is the reload path: the old voice is
                    // stopped and a new one exists only for admitted owners.
                    admitted_owners.contains(&source.owner)
                } else {
                    self.sources
                        .get(&source.owner)
                        .and_then(|entry| entry.voice)
                        .is_some_and(|voice| self.mixer.voice_time(voice).is_some())
                };
                let paused_override = match self.sources.get(&source.owner) {
                    Some(entry) if prepared_source.clip.is_some() => {
                        entry.deferred && entry.paused_override
                    }
                    Some(entry) => entry.paused_override,
                    None => false,
                };
                let paused = paused_override
                    || !source.active
                    || (source.descriptor.spatial_weight() > 0.0 && snapshot.listener.is_none());
                (live && !paused && !source.descriptor.mute)
                    .then_some(source.descriptor.mixer_group.as_deref())
            })
            .collect();
        next_mixer.advance_ducks(&active_duck_sources, valid_elapsed.unwrap_or(0.0));
        for prepared_source in &mut prepared {
            prepared_source.mixer_gain = next_mixer
                .source_chain_gain(prepared_source.source.descriptor.mixer_group.as_deref());
        }
        for PreparedSource {
            source,
            gains,
            lowpass,
            custom_lowpass_cutoff_hz,
            cone_gain,
            itd,
            head_shadow,
            pinna,
            hrtf,
            clip,
            published_revision,
            source_velocity,
            doppler_pitch,
            variant_state,
            microphone_revision,
            mixer_gain,
            needs_new,
            next_state,
            next_started,
        } in prepared
        {
            let inherited = self
                .sources
                .get(&source.owner)
                .map(|old| (old.base_pitch, old.descriptor.pitch));
            // A capacity-deferred source keeps a user pause override across a
            // retry (it did not get a new playback identity). Normal identity
            // replacements still reset voice-local overrides like before.
            let deferred_paused = self
                .sources
                .get(&source.owner)
                .is_some_and(|old| old.deferred && old.paused_override);
            let target_gain = source_voice_gain(&source.descriptor, mixer_gain);
            let routed_bus = usize::from(source.output_bus);
            let admitted = admitted_owners.contains(&source.owner);
            if let Some(clip) = clip {
                let base_pitch = match inherited {
                    Some((base_pitch, old_pitch)) if old_pitch == source.descriptor.pitch => {
                        base_pitch
                    }
                    _ => source.descriptor.pitch,
                };
                let mut pending_seek = self
                    .sources
                    .get(&source.owner)
                    .and_then(|old| old.pending_seek);
                if let Some(old) = self.sources.remove(&source.owner) {
                    self.stop_voice(old.voice)?;
                }
                let d = &source.descriptor;
                let clip_frames = clip.frame_count();
                let stored_clip = clip.clone();
                let range = source.range.map(AudioRange::to_voice_range);
                // A source that stays capacity-deferred while its clip or
                // range is replaced keeps its pending seek, re-clamped to the
                // new playable bounds. Admitted voices are clamped by the
                // mixer seek below.
                if !admitted
                    && let Some(frame) = pending_seek
                    && clip_frames > 0
                {
                    let (start, end) = range
                        .and_then(|range| range.frame_bounds(self.rate, clip_frames).ok())
                        .unwrap_or((0, clip_frames));
                    let last = end.saturating_sub(1).max(start) as u64;
                    pending_seek = Some(frame.clamp(start as u64, last));
                }
                let voice = if admitted {
                    let voice = self.mixer.play_with_range(
                        clip,
                        routed_bus,
                        target_gain,
                        microphone::effective_looping(source),
                        range,
                    )?;
                    // A pending seek recorded while this source had no voice
                    // (deferred, stopped or completed, possibly checkpointed)
                    // starts the new voice at the remembered sample cursor.
                    if let Some(frame) = pending_seek.take() {
                        self.mixer.seek_frame(voice, frame)?;
                    }
                    Some(voice)
                } else {
                    None
                };
                self.sources.insert(
                    source.owner,
                    SourceVoice {
                        descriptor: d.clone(),
                        sample_provider: source.sample_provider,
                        microphone: source.microphone.clone(),
                        microphone_revision,
                        voice,
                        deferred: needs_new && !admitted,
                        admission_order: admission_orders[&source.owner],
                        revision: published_revision,
                        paused_override: deferred_paused,
                        playback: next_state,
                        started: next_started,
                        active: source.active,
                        clip: Some(stored_clip),
                        filters: voxy_audio::AudioFilterSettings::default(),
                        occlusion_gain: source.occlusion_gain,
                        forward: source.forward,
                        cone: source.cone,
                        cone_gain,
                        pinna,
                        pinna_extended: pinna.is_some(),
                        hrtf: hrtf.as_ref().and_then(|hrtf| hrtf.effective.clone()),
                        hrtf_raw: hrtf.as_ref().map(|hrtf| hrtf.raw.clone()),
                        hrtf_blend: hrtf.as_ref().map(|hrtf| hrtf.blend),
                        base_pitch,
                        doppler_pitch: 1.0,
                        velocity: [0.0; 3],
                        range,
                        clip_frames,
                        pending_seek,
                        mixer_gain,
                        output_bus: source.output_bus,
                        voice_gain_target: target_gain,
                        variants: variant_state,
                    },
                );
            } else {
                microphone::insert_silent_source(
                    &mut self.sources,
                    source,
                    admission_orders[&source.owner],
                    published_revision,
                    next_started,
                    mixer_gain,
                );
            }
            let entry = self
                .sources
                .get_mut(&source.owner)
                .ok_or("missing prepared audio source")?;
            entry.playback = next_state;
            entry.started = next_started;
            entry.active = source.active;
            if entry.descriptor.pitch != source.descriptor.pitch {
                entry.base_pitch = source.descriptor.pitch;
            }
            entry.doppler_pitch = doppler_pitch;
            entry.velocity = source_velocity;
            entry.revision = published_revision;
            entry.microphone.clone_from(&source.microphone);
            entry.microphone_revision = microphone_revision;
            let desired_range = source.range.map(AudioRange::to_voice_range);
            let mut applied_filters = if source.descriptor.bypass {
                voxy_audio::AudioFilterSettings::default()
            } else {
                source.filters.clone()
            };
            if let Some(cutoff_hz) = custom_lowpass_cutoff_hz
                && let Some(low_pass) = applied_filters.low_pass.as_mut()
            {
                low_pass.applied_cutoff_hz = Some(cutoff_hz);
            }
            entry.filters = applied_filters.clone();
            if let Some(voice) = entry.voice {
                match self.mixer.pause(
                    voice,
                    entry.paused_override
                        || !source.active
                        || (source.descriptor.spatial_weight() > 0.0
                            && snapshot.listener.is_none()),
                ) {
                    Err(AudioError::InvalidVoice) => entry.voice = None,
                    Err(e) => return Err(e.into()),
                    Ok(()) => {
                        if self.mixer.voice_bus(voice) != Some(routed_bus) {
                            self.mixer.set_voice_bus(voice, routed_bus)?;
                        }
                        if entry.voice_gain_target.to_bits() != target_gain.to_bits() {
                            self.mixer
                                .ramp_voice_gain(voice, target_gain, transition_frames)?;
                            entry.voice_gain_target = target_gain;
                        }
                        self.mixer.ramp_channel_gains(voice, gains, 0)?;
                        if self.mixer.voice_lowpass(voice) != lowpass {
                            self.mixer.set_voice_lowpass(voice, lowpass)?;
                        }
                        let desired_hrtf = hrtf.as_ref().and_then(|hrtf| hrtf.effective.clone());
                        // Enable/retune HRTF before zeroing analytic cues: with
                        // HRTF already active a draining one-shot keeps its
                        // pending tail instead of being released by the ITD
                        // zero setter.
                        if desired_hrtf.is_some() && self.mixer.voice_hrtf(voice) != desired_hrtf {
                            self.mixer.set_voice_hrtf(voice, desired_hrtf.clone())?;
                        }
                        if self.mixer.voice_itd(voice) != Some(itd) {
                            self.mixer.set_voice_itd(voice, itd)?;
                        }
                        if self.mixer.head_shadow(voice) != Some(head_shadow) {
                            self.mixer.set_voice_head_shadow(voice, head_shadow)?;
                        }
                        let pinna_cutoff = pinna.map(|cue| cue.cutoff_hz);
                        if self.mixer.pinna(voice) != pinna_cutoff {
                            self.mixer.set_voice_pinna(voice, pinna_cutoff)?;
                        }
                        let pinna_notch = pinna.map_or(0.0, |cue| cue.notch_depth);
                        if self.mixer.pinna_notch(voice).unwrap_or(0.0) != pinna_notch {
                            self.mixer.set_voice_pinna_notch(voice, pinna_notch)?;
                        }
                        let effective = effective_pitch(entry.base_pitch, entry.doppler_pitch);
                        if self.mixer.speed(voice) != Some(effective) {
                            self.mixer.set_speed(voice, effective)?;
                        }
                        let send = source.effective_reverb_send;
                        if self.mixer.reverb_send(voice) != Some(send) {
                            self.mixer.set_reverb_send(voice, send)?;
                        }
                        if entry.range != desired_range {
                            match self.mixer.set_voice_range(voice, desired_range) {
                                Err(AudioError::InvalidVoice) => entry.voice = None,
                                Err(e) => return Err(e.into()),
                                Ok(()) => entry.range = desired_range,
                            }
                        }
                        if entry.voice.is_some()
                            && self.mixer.voice_filters(voice).as_ref() != Some(&applied_filters)
                        {
                            match self.mixer.set_voice_filters(voice, &applied_filters) {
                                Err(AudioError::InvalidVoice) => entry.voice = None,
                                Err(e) => return Err(e.into()),
                                Ok(()) => {}
                            }
                        }
                        // Clearing HRTF goes last: it may release a draining
                        // one-shot, and no later step touches that voice.
                        if desired_hrtf.is_none() && self.mixer.voice_hrtf(voice).is_some() {
                            self.mixer.set_voice_hrtf(voice, None)?;
                        }
                    }
                }
            }
            if let Some(container) = source.random_container.as_ref()
                && let Some(state) = entry.variants.as_mut()
            {
                // Keep an existing voice's selection state; authored option
                // changes apply at the next playback start or loop wrap.
                state.reconfigure(container);
            }
            entry.descriptor = source.descriptor.clone();
            entry.occlusion_gain = source.occlusion_gain;
            entry.forward = source.forward;
            entry.cone = source.cone;
            entry.cone_gain = cone_gain;
            entry.pinna = pinna;
            entry.pinna_extended = pinna.is_some();
            entry.hrtf = hrtf.as_ref().and_then(|hrtf| hrtf.effective.clone());
            entry.hrtf_raw = hrtf.as_ref().map(|hrtf| hrtf.raw.clone());
            entry.hrtf_blend = hrtf.as_ref().map(|hrtf| hrtf.blend);
            entry.mixer_gain = mixer_gain;
            entry.output_bus = source.output_bus;
            entry.voice_gain_target = target_gain;
        }
        // Commit the previous-position/listener baseline only after the entire
        // apply loop succeeds. Preflight errors leave all state untouched;
        // post-preflight mixer errors may leave earlier apply steps applied, but
        // never advance the baseline used by the next elapsed-time sync.
        self.listener = snapshot.listener;
        self.listener_velocity = listener_velocity;
        self.mixer_runtime = next_mixer;
        self.active_mixer_snapshot = selected_snapshot;
        self.mixer_initialized = true;
        self.positions.clear();
        for source in &snapshot.sources {
            self.positions.insert(source.owner, source.position);
        }
        // Normalize a source whose voice disappeared during apply (for example
        // a stale handle) so intent never claims `Playing` without a voice or a
        // deferral. Admitted/deferred candidates keep their `Playing` state.
        self.refresh_completed_sources();
        microphone::retain_buffers(&mut self.microphones, snapshot);
        Ok(())
    }
    fn validate_buses(
        &self,
        snapshot: &SceneAudioSnapshot,
    ) -> Result<HashSet<usize>, GameplayError> {
        let mut authored_buses = HashSet::new();
        for bus in &snapshot.buses {
            if !bus.valid()
                || usize::from(bus.bus) >= self.buses
                || !authored_buses.insert(usize::from(bus.bus))
            {
                return Err("invalid or duplicate scene audio bus".into());
            }
        }
        Ok(authored_buses)
    }
    fn apply_buses(
        &mut self,
        snapshot: &SceneAudioSnapshot,
        authored_buses: HashSet<usize>,
    ) -> Result<(), GameplayError> {
        // All assets and descriptors were preflighted before modifying any gain.
        for bus in self.authored_buses.difference(&authored_buses) {
            self.mixer.ramp_bus_gain(*bus, 1., 0)?;
        }
        for bus in &snapshot.buses {
            self.mixer
                .ramp_bus_gain(usize::from(bus.bus), bus.gain, 0)?;
        }
        self.authored_buses = authored_buses;
        Ok(())
    }
    fn remove_absent_sources(&mut self, owners: &HashSet<NodeId>) -> Result<(), GameplayError> {
        let removed: Vec<_> = self
            .sources
            .keys()
            .copied()
            .filter(|owner| !owners.contains(owner))
            .collect();
        for owner in removed {
            if let Some(old) = self.sources.remove(&owner) {
                self.stop_voice(old.voice)?;
            }
        }
        Ok(())
    }
    fn stop_voice(&mut self, voice: Option<VoiceId>) -> Result<(), GameplayError> {
        match voice.map(|id| self.mixer.stop(id)) {
            None | Some(Ok(()) | Err(AudioError::InvalidVoice)) => Ok(()),
            Some(Err(e)) => Err(e.into()),
        }
    }

    /// # Errors
    /// Rejects invalid bus/gain.
    pub fn set_bus_gain(&mut self, bus: usize, gain: f32) -> Result<(), AudioError> {
        self.mixer.set_bus_gain(bus, gain)
    }

    /// Current authored bus gain.
    #[must_use]
    pub fn bus_gain(&self, bus: usize) -> Option<f32> {
        self.mixer.bus_gain(bus)
    }

    /// Ramps a bus gain over output frames.
    /// # Errors
    /// Rejects invalid bus/gain.
    pub fn ramp_bus_gain(
        &mut self,
        bus: usize,
        gain: f32,
        frames: u32,
    ) -> Result<(), GameplayError> {
        self.mixer
            .ramp_bus_gain(bus, gain, frames)
            .map_err(GameplayError::from)
    }
    pub fn stop(&mut self) {
        let entries = std::mem::take(&mut self.sources);
        for entry in entries.into_values() {
            let _ = self.stop_voice(entry.voice);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::BoxCollider;
    use crate::audio_scene::AudioRange;
    use crate::{AudioCone, AudioListener, AudioReverb, AudioSource, extract_scene_audio};
    use glam::Vec3;
    use voxy_audio::{
        OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ, ReverbSettings,
    };
    use voxy_scene::{SceneGraph, Transform};
    fn spatial_sine_clip(hz: f32, frames: usize) -> Clip {
        Clip::new(
            48_000,
            (0..frames)
                .map(|i| {
                    let sample = (i as f32 * std::f32::consts::TAU * hz / 48_000.0).sin() * 0.5;
                    [sample, sample]
                })
                .collect(),
        )
        .unwrap()
    }
    fn channel_rms(frames: &[[f32; 2]], channel: usize) -> f32 {
        let sum: f64 = frames
            .iter()
            .map(|frame| f64::from(frame[channel]).powi(2))
            .sum();
        (sum / frames.len() as f64).sqrt() as f32
    }
    fn steady_right_rms(runtime: &mut SceneAudioRuntime, frames: usize) -> f32 {
        let mut output = vec![[0.0; 2]; frames * 2];
        runtime.render(&mut output);
        channel_rms(&output[frames..], 1)
    }
    fn spatial_fixture(
        position: Vec3,
        near: f32,
        far: f32,
        spatial: bool,
        with_listener: bool,
        clip: Clip,
    ) -> (SceneAudioRuntime, NodeId) {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        if with_listener {
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
        }
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial,
                    near,
                    far,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        (runtime, owner)
    }
    fn doppler_clip() -> Clip {
        Clip::new(48_000, vec![[0.25; 2]; 48_000]).unwrap()
    }
    fn doppler_source(spatial: bool) -> AudioSource {
        AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial,
            near: 1.0,
            far: 100.0,
            reverb_send: 1.0,
            ..Default::default()
        }
    }
    fn doppler_scene(
        source_position: Vec3,
        listener_position: Vec3,
        spatial: bool,
    ) -> (SceneGraph, NodeId, NodeId) {
        let mut scene = SceneGraph::new(2);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: listener_position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: source_position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(owner, doppler_source(spatial))
            .unwrap();
        (scene, owner, listener)
    }
    fn move_audio_node(scene: &mut SceneGraph, node: NodeId, translation: Vec3) {
        scene
            .set_local(
                node,
                Transform {
                    translation,
                    ..Transform::default()
                },
            )
            .unwrap();
    }
    fn sync_at_scene(
        runtime: &mut SceneAudioRuntime,
        scene: &SceneGraph,
        elapsed_seconds: f64,
        clip: &Clip,
    ) {
        runtime
            .synchronize_at(
                &extract_scene_audio(scene, 1).unwrap(),
                elapsed_seconds,
                |_| Ok(clip.clone()),
            )
            .unwrap();
    }
    fn sample_bits(frames: &[[f32; 2]]) -> Vec<u32> {
        frames
            .iter()
            .flatten()
            .map(|sample| sample.to_bits())
            .collect()
    }
    fn walled_fixture(
        position: Vec3,
        walls: &[Vec3],
        spatial: bool,
        clip: Clip,
    ) -> (SceneAudioRuntime, NodeId) {
        let mut scene = SceneGraph::new(walls.len() + 2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: position,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        for &wall_position in walls {
            let wall = scene
                .spawn(
                    None,
                    Transform {
                        translation: wall_position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    wall,
                    BoxCollider {
                        half_extents: [0.1, 1.0, 1.0],
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        (runtime, owner)
    }
    fn reverb_fixture(
        reverb: Option<AudioReverb>,
        spatial: bool,
        clip: Clip,
    ) -> (SceneAudioRuntime, NodeId) {
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        if let Some(descriptor) = reverb {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(node, descriptor).unwrap();
        }
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        (runtime, owner)
    }
    fn listener_at_angle(degrees: f32) -> Vec3 {
        let radians = degrees.to_radians();
        Vec3::new(radians.sin() * 2.0, 0.0, -radians.cos() * 2.0)
    }
    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "maps the scene dimensions and toggles for cone routing scenarios"
    )]
    fn cone_fixture(
        angle_degrees: f32,
        cone: Option<AudioCone>,
        spatial: bool,
        with_listener: bool,
        wall_at_midpoint: bool,
        reverb: Option<AudioReverb>,
        clip: Clip,
        looping: bool,
    ) -> (SceneAudioRuntime, NodeId) {
        let mut scene = SceneGraph::new(6);
        let mut listener_position = None;
        if with_listener {
            let position = listener_at_angle(angle_degrees);
            listener_position = Some(position);
            let listener = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
        }
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping,
                    spatial,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        if let Some(cone) = cone {
            scene.insert_component(owner, cone).unwrap();
        }
        if wall_at_midpoint && let Some(position) = listener_position {
            let wall = scene
                .spawn(
                    None,
                    Transform {
                        translation: position * 0.5,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    wall,
                    BoxCollider {
                        half_extents: [0.15; 3],
                    },
                )
                .unwrap();
        }
        if let Some(descriptor) = reverb {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(node, descriptor).unwrap();
        }
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        (runtime, owner)
    }
    #[test]
    fn authored_bus_changes_preserve_cursor_and_failed_preflight_preserves_gain() {
        let mut scene = SceneGraph::new(3);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let bus = scene.spawn(None, Transform::default()).unwrap();
        let duplicate = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                source,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.,
                    looping: true,
                    spatial: false,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(bus, crate::AudioBus { bus: 0, gain: 0.5 })
            .unwrap();
        let clip = Clip::new(48000, vec![[0.8; 2], [0.4; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let mut snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        let mut output = [[0.; 2]; 1];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.4).abs() < 1e-6);
        snapshot.buses[0].gain = 0.;
        assert!(
            runtime
                .synchronize_published(&snapshot, |_| Ok(2), |_| Err("failed reload".into()))
                .is_err()
        );
        runtime.render(&mut output);
        assert!((output[0][0] - 0.2).abs() < 1e-6);
        snapshot.buses[0].gain = 0.25;
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| panic!("gain must keep clip"))
            .unwrap();
        runtime.render(&mut output);
        assert!((output[0][0] - 0.2).abs() < 1e-6);
        scene
            .insert_component(duplicate, crate::AudioBus { bus: 0, gain: 1. })
            .unwrap();
        assert!(extract_scene_audio(&scene, 1).is_err());
        scene.set_active(duplicate, false).unwrap();
        scene.set_active(bus, false).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| panic!("activation must keep clip"),
            )
            .unwrap();
        runtime.render(&mut output);
        assert!((output[0][0] - 0.4).abs() < 1e-6);
    }
    #[test]
    fn same_asset_publications_reload_atomically_and_motion_keeps_cursor() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    import_settings: None,
                    asset: "tone".into(),
                    bus: 0,
                    gain: 1.,
                    looping: true,
                    spatial: false,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let old = Clip::new(48000, vec![[0.5; 2], [0.25; 2]]).unwrap();
        let new = Clip::new(48000, vec![[0.75; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(old.clone()))
            .unwrap();
        let mut output = [[0.; 2]; 1];
        runtime.render(&mut output);
        runtime
            .synchronize_published(
                &snapshot,
                |_| Ok(1),
                |_| panic!("unchanged publication must not resolve again"),
            )
            .unwrap();
        assert!(
            runtime
                .synchronize_published(&snapshot, |_| Ok(2), |_| Err("decode failed".into()))
                .is_err()
        );
        runtime.render(&mut output);
        assert!((output[0][0] - 0.25).abs() < 1e-6);
        assert!(
            runtime
                .synchronize_published(
                    &snapshot,
                    |_| Err("publication unavailable".into()),
                    |_| unreachable!()
                )
                .is_err()
        );
        runtime
            .synchronize_published(&snapshot, |_| Ok(2), |_| Ok(new.clone()))
            .unwrap();
        runtime.render(&mut output);
        assert!((output[0][0] - 0.75).abs() < 1e-6);
        runtime.stop();
    }

    #[test]
    fn scene_mixer_moves_pauses_preserves_on_failure_and_consumes_one_shots() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X,
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            import_settings: None,
            asset: "tone".into(),
            bus: 0,
            gain: 1.,
            looping: true,
            spatial: true,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2], [0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let mut out = [[0.; 2]; 1];
        runtime.render(&mut out);
        assert!(out[0][0].abs() < 1e-6 && (out[0][1] - 0.5).abs() < 1e-6);
        scene.set_active(owner, false).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("existing clip should be retained")
            })
            .unwrap();
        runtime.render(&mut out);
        assert!(out[0].iter().all(|v| v.abs() < 1e-6));
        scene.set_active(owner, true).unwrap();
        scene
            .set_local(
                owner,
                Transform {
                    translation: -Vec3::X,
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| unreachable!())
            .unwrap();
        let mut broken = extract_scene_audio(&scene, 1).unwrap();
        broken.sources[0].descriptor.asset = "missing".into();
        assert!(
            runtime
                .synchronize(&broken, |_| Err("missing".into()))
                .is_err()
        );
        runtime.render(&mut out);
        assert!((out[0][0] - 0.25).abs() < 1e-6 && out[0][1].abs() < 1e-6);
        scene
            .insert_component(
                owner,
                AudioSource {
                    looping: false,
                    ..descriptor
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        runtime.render(&mut [[0.; 2]; 2]);
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| unreachable!())
            .unwrap();
        runtime.render(&mut out);
        assert!(out[0].iter().all(|v| v.abs() < 1e-6));
        scene.remove_subtree(owner).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| unreachable!())
            .unwrap();
        assert!(runtime.sources.is_empty());
        runtime.stop();
    }
    #[test]
    fn source_gain_pause_and_stop_control_the_voice() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[1.0; 2], [1.0; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        let mut output = [[0.0; 2]; 1];
        runtime.render(&mut output);
        assert!(output[0][0] > 0.5);
        assert!(runtime.set_source_gain(owner, 0.25).unwrap());
        runtime.render(&mut output);
        assert!((output[0][0] - 0.25).abs() < 1e-6);
        assert!(runtime.set_source_paused(owner, true).unwrap());
        runtime.render(&mut output);
        assert_eq!(output[0][0], 0.0);
        assert!(runtime.set_source_paused(owner, false).unwrap());
        runtime.render(&mut output);
        assert!(runtime.stop_source(owner).unwrap());
        runtime.render(&mut output);
        assert_eq!(output[0][0], 0.0);
    }
    #[test]
    fn source_seek_moves_the_voice_cursor() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.1; 2], [0.2; 2], [0.3; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        let seconds = 2.0 / 48000.0;
        assert!(runtime.seek_source(owner, seconds).unwrap());
        assert!((runtime.source_time(owner).unwrap() - seconds).abs() < 1e-6);
        let mut output = [[0.0; 2]; 1];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.3).abs() < 1e-6);
        assert!(runtime.seek_source(owner, -1.0).is_err());
    }
    #[test]
    fn source_looping_toggle_restarts_at_end() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.1; 2], [0.2; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(runtime.set_source_looping(owner, true).unwrap());
        assert_eq!(runtime.source_looping(owner), Some(true));
        let mut output = [[0.0; 2]; 3];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.1).abs() < 1e-6);
        assert!((output[1][0] - 0.2).abs() < 1e-6);
        assert!((output[2][0] - 0.1).abs() < 1e-6);
    }
    #[test]
    fn source_pitch_advances_the_voice_faster() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.1; 2], [0.2; 2], [0.3; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(runtime.set_source_pitch(owner, 2.0).unwrap());
        assert_eq!(runtime.source_pitch(owner), Some(2.0));
        let mut output = [[0.0; 2]; 2];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.1).abs() < 1e-6);
        assert!((output[1][0] - 0.3).abs() < 1e-6);
        assert!(runtime.set_source_pitch(owner, 0.1).is_err());
    }
    #[test]
    fn doppler_source_approach_recede_and_stationary_update_without_restart() {
        let clip = doppler_clip();
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        // First elapsed sync establishes the baseline with zero derived velocity.
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        let initial_time = runtime.source_time(owner).unwrap();
        // Approaching: 10 -> 5 m in 0.1 s gives -50 m/s along +X toward origin.
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let approaching = runtime.source_doppler_pitch(owner).unwrap();
        let expected_approach = crate::compute_doppler_pitch_shift(
            [5.0, 0.0, 0.0],
            [-50.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        assert!((approaching - expected_approach).abs() < 1e-6);
        assert!(approaching > 1.0);
        assert_eq!(runtime.source_velocity(owner), Some([-50.0, 0.0, 0.0]));
        assert_eq!(runtime.source_time(owner), Some(initial_time));
        runtime.render(&mut [[0.0; 2]; 480]);
        let approaching_time = runtime.source_time(owner).unwrap();
        let advanced = approaching_time - initial_time;
        let expected = 480.0 * f64::from(approaching) / 48_000.0;
        assert!(
            (advanced - expected).abs() < 1e-4,
            "{advanced} vs {expected}"
        );
        assert!(advanced > 480.0 / 48_000.0);
        // Receding: 5 -> 10 m in 0.1 s gives +50 m/s away from the listener.
        move_audio_node(&mut scene, owner, Vec3::new(10.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let receding = runtime.source_doppler_pitch(owner).unwrap();
        let expected_recede = crate::compute_doppler_pitch_shift(
            [10.0, 0.0, 0.0],
            [50.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        assert!((receding - expected_recede).abs() < 1e-6);
        assert!(receding < 1.0);
        assert_eq!(runtime.source_velocity(owner), Some([50.0, 0.0, 0.0]));
        assert_eq!(runtime.source_time(owner), Some(approaching_time));
        runtime.render(&mut [[0.0; 2]; 480]);
        let receding_time = runtime.source_time(owner).unwrap();
        let advanced = receding_time - approaching_time;
        let expected = 480.0 * f64::from(receding) / 48_000.0;
        assert!(
            (advanced - expected).abs() < 1e-4,
            "{advanced} vs {expected}"
        );
        assert!(advanced < 480.0 / 48_000.0);
        // The historical non-Doppler variant resets Doppler to unit without
        // restarting the voice and records the current position as baseline.
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_time(owner), Some(receding_time));
        // Stationary sync restores unit Doppler while preserving the cursor.
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_time(owner), Some(receding_time));
        runtime.render(&mut [[0.0; 2]; 480]);
        let stationary_advanced = runtime.source_time(owner).unwrap() - receding_time;
        assert!((stationary_advanced - 480.0 / 48_000.0).abs() < 1e-4);
    }
    #[test]
    fn doppler_listener_motion_invalid_dt_and_non_spatial_bypass() {
        let clip = doppler_clip();
        let (mut scene, owner, listener) =
            doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.listener_velocity(), Some([0.0; 3]));
        // Listener moves toward the source: 0 -> 2 m in 0.1 s (+20 m/s) => pitch up.
        move_audio_node(&mut scene, listener, Vec3::new(2.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.listener_velocity(), Some([20.0, 0.0, 0.0]));
        let toward = runtime.source_doppler_pitch(owner).unwrap();
        let expected = crate::compute_doppler_pitch_shift(
            [10.0, 0.0, 0.0],
            [0.0; 3],
            [2.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            343.0,
        );
        assert!((toward - expected).abs() < 1e-6);
        assert!(toward > 1.0);
        // Listener reverses and moves away: 2 -> -2 m in 0.1 s (-40 m/s) => pitch down.
        move_audio_node(&mut scene, listener, Vec3::new(-2.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.listener_velocity(), Some([-40.0, 0.0, 0.0]));
        let away = runtime.source_doppler_pitch(owner).unwrap();
        let expected = crate::compute_doppler_pitch_shift(
            [10.0, 0.0, 0.0],
            [0.0; 3],
            [-2.0, 0.0, 0.0],
            [-40.0, 0.0, 0.0],
            343.0,
        );
        assert!((away - expected).abs() < 1e-6);
        assert!(away < 1.0);
        // Zero/negative/nonfinite elapsed time: zero velocities and no shift.
        for (index, dt) in [0.0_f64, -0.1, f64::NAN, f64::INFINITY]
            .into_iter()
            .enumerate()
        {
            let x = 5.0 - index as f32;
            move_audio_node(&mut scene, owner, Vec3::new(x, 0.0, 0.0));
            sync_at_scene(&mut runtime, &scene, dt, &clip);
            assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0), "dt {dt}");
            assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]), "dt {dt}");
            assert_eq!(runtime.listener_velocity(), Some([0.0; 3]), "dt {dt}");
            assert_eq!(runtime.source_pitch(owner), Some(1.0), "dt {dt}");
        }
        // A following valid elapsed sync derives motion from the last baseline.
        move_audio_node(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert!(runtime.source_doppler_pitch(owner).unwrap() > 1.0);
        // Non-spatial sources derive velocities but never apply Doppler.
        let (mut scene, owner, listener) =
            doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, false);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(4.0, 0.0, 0.0));
        move_audio_node(&mut scene, listener, Vec3::new(1.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_velocity(owner), Some([-60.0, 0.0, 0.0]));
        assert_eq!(runtime.listener_velocity(), Some([10.0, 0.0, 0.0]));
    }
    #[test]
    fn doppler_stationary_path_is_bit_identical_to_non_doppler_sync() {
        let clip = spatial_sine_clip(440.0, 48_000);
        let (scene, owner, _) = doppler_scene(Vec3::new(3.0, 0.0, 0.0), Vec3::ZERO, true);
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut doppler = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let mut control = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        for (block, frames) in [1usize, 7, 31, 0].into_iter().enumerate() {
            doppler
                .synchronize_published_at(&snapshot, 1.0 / 60.0, |_| Ok(7), |_| Ok(clip.clone()))
                .unwrap();
            control
                .synchronize_published(&snapshot, |_| Ok(7), |_| Ok(clip.clone()))
                .unwrap();
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            doppler.render(&mut a);
            control.render(&mut b);
            assert_eq!(sample_bits(&a), sample_bits(&b), "block {block}");
        }
        assert_eq!(doppler.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(doppler.source_pitch(owner), Some(1.0));
    }
    #[test]
    fn doppler_teleport_saturates_velocity_and_pitch_bounds() {
        let clip = doppler_clip();
        // Approaching teleport saturates at the component and factor clamps.
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 1e-9, &clip);
        assert_eq!(
            runtime.source_velocity(owner),
            Some([-1_000_000.0, 0.0, 0.0])
        );
        assert_eq!(runtime.source_doppler_pitch(owner), Some(4.0));
        assert_eq!(runtime.source_pitch(owner), Some(4.0));
        // Receding listener teleport saturates at the lower factor clamp.
        let (mut scene, owner, listener) =
            doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, listener, Vec3::new(-1000.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 1e-9, &clip);
        assert_eq!(runtime.listener_velocity(), Some([-1_000_000.0, 0.0, 0.0]));
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(0.25));
        assert_eq!(runtime.source_pitch(owner), Some(0.25));
    }
    #[test]
    fn doppler_base_pitch_composes_clamps_and_keeps_cursor_continuity() {
        let clip = doppler_clip();
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let doppler = runtime.source_doppler_pitch(owner).unwrap();
        let expected_doppler = crate::compute_doppler_pitch_shift(
            [5.0, 0.0, 0.0],
            [-50.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        assert!((doppler - expected_doppler).abs() < 1e-6);
        // Base 2.0 composes with Doppler: effective = clamp(2 * doppler, 0.25..=4).
        let before = runtime.source_time(owner).unwrap();
        assert!(runtime.set_source_pitch(owner, 2.0).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(2.0));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(doppler));
        let expected_effective = (2.0 * doppler).clamp(0.25, 4.0);
        assert_eq!(runtime.source_pitch(owner), Some(expected_effective));
        runtime.render(&mut [[0.0; 2]; 480]);
        let advanced = runtime.source_time(owner).unwrap() - before;
        let expected = 480.0 * f64::from(expected_effective) / 48_000.0;
        assert!(
            (advanced - expected).abs() < 1e-4,
            "{advanced} vs {expected}"
        );
        // Base 4.0 with approaching Doppler clamps to the top speed.
        assert!(runtime.set_source_pitch(owner, 4.0).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(4.0));
        assert_eq!(runtime.source_pitch(owner), Some(4.0));
        // Receding teleport leaves base 0.25 composed below the minimum clamp.
        move_audio_node(&mut scene, owner, Vec3::new(100.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.01, &clip);
        let receding = runtime.source_doppler_pitch(owner).unwrap();
        assert!(receding < 1.0);
        assert!(runtime.set_source_pitch(owner, 0.25).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(0.25));
        assert_eq!(runtime.source_pitch(owner), Some(0.25));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(receding));
        for invalid in [0.1_f32, 4.1, f32::NAN, f32::INFINITY] {
            assert!(runtime.set_source_pitch(owner, invalid).is_err());
        }
        assert_eq!(runtime.source_base_pitch(owner), Some(0.25));
        // Stationary sync resets Doppler to 1 but retains the base pitch.
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(0.25));
        assert_eq!(runtime.source_base_pitch(owner), Some(0.25));
    }
    #[test]
    fn doppler_source_removal_and_readd_resets_velocity_and_base_pitch() {
        let clip = doppler_clip();
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let source = doppler_source(true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert!(runtime.source_doppler_pitch(owner).unwrap() > 1.0);
        assert!(runtime.set_source_pitch(owner, 2.0).unwrap());
        // Removing the source drops its position baseline and base pitch.
        scene.remove_component::<AudioSource>(owner).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), None);
        assert_eq!(runtime.source_pitch(owner), None);
        // Re-adding the same owner is a spawn: no previous position, no shift,
        // and the base pitch resets to 1.0.
        scene.insert_component(owner, source).unwrap();
        move_audio_node(&mut scene, owner, Vec3::new(4.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_base_pitch(owner), Some(1.0));
        // Motion after the spawn baseline derives Doppler again.
        move_audio_node(&mut scene, owner, Vec3::new(3.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert!(runtime.source_doppler_pitch(owner).unwrap() > 1.0);
        // Removing and re-adding the component *between* syncs keeps the previous
        // source position, so the jump is positional motion rather than a spawn.
        scene.remove_component::<AudioSource>(owner).unwrap();
        scene.insert_component(owner, doppler_source(true)).unwrap();
        move_audio_node(&mut scene, owner, Vec3::new(100.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.01, &clip);
        assert_eq!(runtime.source_velocity(owner), Some([9700.0, 0.0, 0.0]));
        assert!(runtime.source_doppler_pitch(owner).unwrap() < 1.0);
    }
    #[test]
    fn elapsed_sync_preflight_failure_preserves_baseline_and_voice() {
        let clip = doppler_clip();
        let (mut scene, owner, listener) =
            doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot0 = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot0, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        let baseline_time = runtime.source_time(owner).unwrap();
        // Move both endpoints, then force a preflight error with a new revision
        // whose clip resolution fails before any apply step runs.
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        move_audio_node(&mut scene, listener, Vec3::new(2.0, 0.0, 0.0));
        let snapshot1 = extract_scene_audio(&scene, 1).unwrap();
        assert!(
            runtime
                .synchronize_published_at(&snapshot1, 0.1, |_| Ok(2), |_| Err("missing".into()))
                .is_err()
        );
        assert_eq!(runtime.source_velocity(owner), Some([0.0; 3]));
        assert_eq!(runtime.listener_velocity(), Some([0.0; 3]));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_time(owner), Some(baseline_time));
        // The failed sync did not advance the baseline, so the next successful
        // elapsed sync derives motion from the previous successful positions.
        runtime
            .synchronize_published_at(&snapshot1, 0.1, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_velocity(owner), Some([-50.0, 0.0, 0.0]));
        assert_eq!(runtime.listener_velocity(), Some([20.0, 0.0, 0.0]));
        assert!(runtime.source_doppler_pitch(owner).unwrap() > 1.0);
    }
    #[test]
    fn source_pitch_update_is_atomic_and_voice_none_retains_base() {
        let clip = doppler_clip();
        let (scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(runtime.set_source_pitch(owner, 1.5).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_pitch(owner), Some(1.5));
        // Owner present but voice stopped: Ok(false), base pitch retained.
        assert!(runtime.stop_source(owner).unwrap());
        assert!(!runtime.set_source_pitch(owner, 2.5).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_pitch(owner), None);
        // A publication replacement creates a new voice using the retained base.
        runtime
            .synchronize_published(&snapshot, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_base_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_pitch(owner), Some(1.5));
        // Force a stale voice reference so mixer.set_speed fails; the base pitch
        // and mixer state must both remain unchanged.
        let voice = runtime.sources.get(&owner).unwrap().voice.unwrap();
        runtime.mixer.stop(voice).unwrap();
        assert_eq!(runtime.source_pitch(owner), None);
        assert!(runtime.set_source_pitch(owner, 3.0).is_err());
        assert_eq!(runtime.source_base_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_pitch(owner), None);
        // Absent owners also return Ok(false) without any state to update.
        let mut absent = SceneGraph::new(1);
        let missing = absent.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.set_source_pitch(missing, 2.0).unwrap());
        assert_eq!(runtime.source_base_pitch(missing), None);
        assert_eq!(runtime.source_pitch(missing), None);
    }
    #[test]
    fn source_range_reapplies_spatial_attenuation() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert!(runtime.set_source_range(owner, 1.0, 3.0).unwrap());
        // The source is outside `near`, so the air-absorption low-pass adds a brief
        // startup transient that settles to unity DC gain; 128 frames reach steady state
        // while the 0.5 range attenuation still controls the level.
        let mut output = [[0.0; 2]; 128];
        runtime.render(&mut output);
        let steady = output[127];
        assert!(steady[0].abs() < 1e-6);
        assert!((steady[1] - 0.25).abs() < 1e-5);
        assert!(runtime.set_source_range(owner, 1.0, 1.0).is_err());
    }
    #[test]
    fn source_spatial_toggle_routes_channels() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        // At 2 m the air-absorption low-pass settles to unity DC gain after its startup
        // transient; the 0.75 range attenuation still places the steady right level at 0.375.
        let mut output = [[0.0; 2]; 128];
        runtime.render(&mut output);
        let steady = output[127];
        assert!(steady[0].abs() < 1e-6);
        assert!((steady[1] - 0.375).abs() < 1e-5);
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        let mut output = [[0.0; 2]; 1];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.5).abs() < 1e-6);
        assert!((output[0][1] - 0.5).abs() < 1e-6);
    }
    #[test]
    fn bus_gain_ramp_is_visible_to_the_runtime() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(runtime.bus_gain(0), Some(1.0));
        runtime.ramp_bus_gain(0, 0.0, 2).unwrap();
        let mut output = [[0.0; 2]; 2];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.25).abs() < 1e-6);
        assert!((output[1][0] - 0.0).abs() < 1e-6);
        assert!(runtime.ramp_bus_gain(9, 0.0, 0).is_err());
    }
    #[test]
    fn source_gain_ramp_interpolates_output() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        runtime.ramp_source_gain(owner, 0.0, 2).unwrap();
        let mut output = [[0.0; 2]; 2];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.25).abs() < 1e-6);
        assert!(output[1][0].abs() < 1e-6);
        assert!(runtime.ramp_source_gain(owner, 2.0, 0).is_err());
    }
    #[test]
    fn source_gain_fade_uses_wall_clock_frame_count() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        runtime.fade_source_gain(owner, 0.0, 2.0 / 48000.0).unwrap();
        let mut output = [[0.0; 2]; 2];
        runtime.render(&mut output);
        assert!((output[0][0] - 0.25).abs() < 1e-6);
        assert!(output[1][0].abs() < 1e-6);
        assert!(runtime.fade_source_gain(owner, 1.0, -1.0).is_err());
    }
    #[test]
    fn source_bus_route_changes_output_bus() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 2).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        runtime.set_bus_gain(1, 0.0).unwrap();
        assert!(runtime.set_source_bus(owner, 1).unwrap());
        assert_eq!(runtime.source_bus(owner), Some(1));
        let mut output = [[0.0; 2]; 1];
        runtime.render(&mut output);
        assert!(output[0][0].abs() < 1e-6);
        assert!(runtime.set_source_bus(owner, 9).is_err());
    }
    #[test]
    fn source_setter_getters_reflect_runtime_state() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        runtime
            .synchronize_published(
                &extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(runtime.source_gain(owner), Some(1.0));
        runtime.set_source_gain(owner, 0.25).unwrap();
        assert_eq!(runtime.source_gain(owner), Some(0.25));
        runtime.set_source_spatial(owner, true).unwrap();
        assert_eq!(runtime.source_spatial(owner), Some(true));
        runtime.set_source_paused(owner, true).unwrap();
        assert_eq!(runtime.source_paused(owner), Some(true));
        runtime.set_source_paused(owner, false).unwrap();
        assert_eq!(runtime.source_paused(owner), Some(false));
        runtime.set_source_range(owner, 2.0, 8.0).unwrap();
        assert_eq!(runtime.source_range(owner), Some((2.0, 8.0)));
    }
    #[test]
    fn near_source_bypasses_air_absorption_lowpass_exactly() {
        let (mut runtime, owner) = spatial_fixture(
            Vec3::X,
            1.0,
            5.0,
            true,
            true,
            Clip::new(48_000, vec![[0.25; 2]]).unwrap(),
        );
        assert_eq!(runtime.source_lowpass(owner), None);
        let mut output = [[0.0; 2]; 8];
        runtime.render(&mut output);
        assert_eq!(output, [[0.0, 0.25]; 8]);
        let (mut silent, owner) = spatial_fixture(
            Vec3::X * 2.0,
            1.0,
            5.0,
            true,
            false,
            Clip::new(48_000, vec![[0.25; 2]]).unwrap(),
        );
        assert_eq!(silent.source_lowpass(owner), None);
        silent.render(&mut output);
        assert_eq!(output, [[0.0; 2]; 8]);
    }
    #[test]
    fn distant_spatial_source_attenuates_high_frequencies_and_keeps_pan() {
        let distance = 100.0_f32;
        let (near, far) = (1.0_f32, 200.0_f32);
        let attenuation = (far - distance) / (far - near);
        let (mut low, low_owner) = spatial_fixture(
            Vec3::X * distance,
            near,
            far,
            true,
            true,
            spatial_sine_clip(100.0, 4_800),
        );
        let (mut high, high_owner) = spatial_fixture(
            Vec3::X * distance,
            near,
            far,
            true,
            true,
            spatial_sine_clip(8_000.0, 4_800),
        );
        let cutoff = low.source_lowpass(low_owner).unwrap();
        assert_eq!(cutoff, high.source_lowpass(high_owner).unwrap());
        assert!((3_900.0..4_100.0).contains(&cutoff), "cutoff {cutoff}");
        let mut low_out = vec![[0.0; 2]; 9_600];
        let mut high_out = vec![[0.0; 2]; 9_600];
        low.render(&mut low_out);
        high.render(&mut high_out);
        let expected = 0.5 / std::f32::consts::SQRT_2 * attenuation;
        let low_rms = channel_rms(&low_out[4_800..], 1);
        let high_rms = channel_rms(&high_out[4_800..], 1);
        assert!(
            (low_rms / expected - 1.0).abs() < 0.02,
            "low {low_rms} expected {expected}"
        );
        assert!(
            high_rms < expected * 0.4,
            "high {high_rms} expected {expected}"
        );
        assert!(
            high_rms > expected * 0.05,
            "high filter must not silence: {high_rms}"
        );
        assert!(low_out[4_800..].iter().all(|f| f[0].abs() < 1e-6));
        assert!(high_out[4_800..].iter().all(|f| f[0].abs() < 1e-6));
    }
    #[test]
    fn non_spatial_and_listenerless_sources_bypass_lowpass() {
        let clip = Clip::new(48_000, vec![[0.2, 0.4]]).unwrap();
        let (mut non_spatial, owner) =
            spatial_fixture(Vec3::X * 100.0, 1.0, 200.0, false, true, clip.clone());
        assert_eq!(non_spatial.source_lowpass(owner), None);
        let mut output = [[0.0; 2]; 4];
        non_spatial.render(&mut output);
        assert_eq!(output, [[0.2, 0.4]; 4]);
        let (mut no_listener, owner) =
            spatial_fixture(Vec3::X * 100.0, 1.0, 200.0, true, false, clip);
        assert_eq!(no_listener.source_lowpass(owner), None);
        no_listener.render(&mut output);
        assert_eq!(output, [[0.0; 2]; 4]);
    }
    #[test]
    fn spatial_geometry_and_range_changes_recompute_lowpass() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let two_m = runtime.source_lowpass(owner).unwrap();
        assert!((11_600.0..11_800.0).contains(&two_m), "2 m cutoff {two_m}");
        // Moving the source through synchronize updates cutoff and range gain.
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::X * 100.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    far: 200.0,
                    ..descriptor.clone()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let hundred_m = runtime.source_lowpass(owner).unwrap();
        assert!((3_900.0..4_100.0).contains(&hundred_m));
        assert!(hundred_m < two_m);
        let attenuation = (200.0 - 100.0) / (200.0 - 1.0);
        let mut output = vec![[0.0; 2]; 128];
        runtime.render(&mut output);
        assert!(output[127][0].abs() < 1e-6);
        assert!((output[127][1] - 0.25 * attenuation).abs() < 1e-4);
        // Extending near across the distance bypasses the low-pass and restores unity gain.
        assert!(runtime.set_source_range(owner, 100.0, 200.0).unwrap());
        assert_eq!(runtime.source_lowpass(owner), None);
        let mut output = [[0.0; 2]; 4];
        runtime.render(&mut output);
        assert!(
            output
                .iter()
                .all(|f| f[0].abs() < 1e-6 && (f[1] - 0.25).abs() < 1e-6)
        );
        // Shrinking near re-arms the filter; disabling spatial bypasses pan and filter.
        assert!(runtime.set_source_range(owner, 1.0, 200.0).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(hundred_m));
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        assert_eq!(runtime.source_lowpass(owner), None);
        runtime.render(&mut output);
        assert!(
            output
                .iter()
                .all(|f| (f[0] - 0.25).abs() < 1e-6 && (f[1] - 0.25).abs() < 1e-6)
        );
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(hundred_m));
    }
    #[test]
    fn listener_motion_recomputes_lowpass() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 100.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 200.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let hundred_m = runtime.source_lowpass(owner).unwrap();
        assert!((3_900.0..4_100.0).contains(&hundred_m));
        // A co-located listener moves the source inside `near` and bypasses.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::X * 100.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_lowpass(owner), None);
        // A 50 m separation retunes the cutoff between 4 kHz and 5 kHz.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::X * 50.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let fifty_m = runtime.source_lowpass(owner).unwrap();
        assert!(
            (4_900.0..5_100.0).contains(&fifty_m),
            "50 m cutoff {fifty_m}"
        );
    }
    #[test]
    fn static_walls_scale_spatial_gains_and_keep_pan_and_lowpass() {
        let source = Vec3::X * 4.0;
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let attenuation = (10.0_f32 - 4.0) / (10.0 - 1.0);
        let render_steady = |walls: &[Vec3]| {
            let (mut runtime, owner) = walled_fixture(source, walls, true, clip.clone());
            let occlusion = runtime.source_occlusion(owner).unwrap();
            let cutoff = runtime.source_lowpass(owner).unwrap();
            let mut output = vec![[0.0; 2]; 128];
            runtime.render(&mut output);
            (occlusion, cutoff, output)
        };
        let (clear_occ, clear_cutoff, clear) = render_steady(&[]);
        assert_eq!(clear_occ, 1.0);
        assert!((9_700.0..9_900.0).contains(&clear_cutoff));
        let (one_occ, one_cutoff, one) = render_steady(&[Vec3::X * 2.0]);
        assert_eq!(one_occ, 0.5);
        // Occlusion muffle (2400 Hz) is lower than the 4 m air-absorption cutoff.
        assert_eq!(one_cutoff, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
        assert!(one_cutoff < clear_cutoff);
        let (two_occ, two_cutoff, two) = render_steady(&[Vec3::X * 1.5, Vec3::X * 2.5]);
        assert_eq!(two_occ, 0.25);
        assert_eq!(two_cutoff, 1_200.0);
        assert!(two_cutoff < one_cutoff);
        let (behind_occ, behind_cutoff, behind) = render_steady(&[Vec3::X * 6.0]);
        assert_eq!(behind_occ, 1.0);
        // A wall behind the source neither occludes nor muffles.
        assert_eq!(behind_cutoff, clear_cutoff);
        let expected = |occlusion: f32| 0.25 * attenuation * occlusion;
        assert!(clear[127][0].abs() < 1e-6 && clear[127][1] > 0.0);
        assert!((clear[127][1] - expected(clear_occ)).abs() < 1e-5);
        assert!((one[127][1] - expected(one_occ)).abs() < 1e-5);
        assert!((two[127][1] - expected(two_occ)).abs() < 1e-5);
        assert_eq!(behind, clear);
        assert!(one[127][1] < clear[127][1] && two[127][1] < one[127][1]);
        assert!(one[127][0].abs() < 1e-6 && two[127][0].abs() < 1e-6);
    }
    #[test]
    fn occlusion_preserves_off_axis_pan_and_lowpass() {
        let source = Vec3::new(3.0, 0.0, 4.0);
        let wall = Vec3::new(1.5, 0.0, 2.0);
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let (mut runtime, owner) = walled_fixture(source, &[wall], true, clip);
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        let cutoff = runtime.source_lowpass(owner).unwrap();
        assert_eq!(cutoff, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
        let mut output = vec![[0.0; 2]; 128];
        runtime.render(&mut output);
        let steady = output[127];
        let distance = 5.0_f32;
        let attenuation = (10.0 - distance) / (10.0 - 1.0);
        let right_gain = ((1.0 + 0.6) * 0.5_f32).sqrt() * attenuation * 0.5;
        let left_gain = ((1.0 - 0.6) * 0.5_f32).sqrt() * attenuation * 0.5;
        assert!((steady[1] - 0.25 * right_gain).abs() < 1e-5);
        assert!((steady[0] - 0.25 * left_gain).abs() < 1e-5);
        assert!((steady[1] / steady[0] - 2.0).abs() < 1e-5);
    }
    #[test]
    fn occluded_near_source_muffles_while_clear_near_stays_exact() {
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let source = Vec3::X * 0.75;
        let (mut clear, clear_owner) = walled_fixture(source, &[], true, clip.clone());
        assert_eq!(clear.source_occlusion(clear_owner), Some(1.0));
        assert_eq!(clear.source_lowpass(clear_owner), None);
        let mut output = [[0.0; 2]; 8];
        clear.render(&mut output);
        assert_eq!(output, [[0.0, 0.25]; 8]);
        // Occlusion muffle applies inside `near`, where air absorption bypasses.
        let (mut occluded, owner) = walled_fixture(source, &[Vec3::X * 0.3], true, clip);
        assert_eq!(occluded.source_occlusion(owner), Some(0.5));
        assert_eq!(
            occluded.source_lowpass(owner),
            Some(OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ)
        );
        let mut output = vec![[0.0; 2]; 512];
        occluded.render(&mut output);
        assert!(output[511][0].abs() < 1e-6);
        assert!((output[511][1] - 0.125).abs() < 1e-5);
    }
    #[test]
    fn occluded_sources_attenuate_high_frequencies_against_clear() {
        let near_source = Vec3::X * 0.75;
        let (mut clear_near, _) =
            walled_fixture(near_source, &[], true, spatial_sine_clip(8_000.0, 4_800));
        let (mut occluded_near, _) = walled_fixture(
            near_source,
            &[Vec3::X * 0.3],
            true,
            spatial_sine_clip(8_000.0, 4_800),
        );
        let clear_near_rms = steady_right_rms(&mut clear_near, 4_800);
        let occluded_near_rms = steady_right_rms(&mut occluded_near, 4_800);
        assert!(occluded_near_rms < clear_near_rms * 0.15);
        assert!(occluded_near_rms > clear_near_rms * 0.005);
        let far_source = Vec3::X * 4.0;
        let (mut clear_far, _) =
            walled_fixture(far_source, &[], true, spatial_sine_clip(8_000.0, 4_800));
        let (mut one_wall, _) = walled_fixture(
            far_source,
            &[Vec3::X * 2.0],
            true,
            spatial_sine_clip(8_000.0, 4_800),
        );
        let (mut two_walls, _) = walled_fixture(
            far_source,
            &[Vec3::X * 1.5, Vec3::X * 2.5],
            true,
            spatial_sine_clip(8_000.0, 4_800),
        );
        let clear_far_rms = steady_right_rms(&mut clear_far, 4_800);
        let one_rms = steady_right_rms(&mut one_wall, 4_800);
        let two_rms = steady_right_rms(&mut two_walls, 4_800);
        assert!(one_rms < clear_far_rms * 0.15);
        assert!(two_rms < one_rms * 0.3);
        assert!(two_rms > 0.0);
    }
    #[test]
    fn three_and_four_surfaces_clamp_to_muffle_floor() {
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        for (walls, occlusion) in [
            (vec![Vec3::X * 1.0, Vec3::X * 2.0, Vec3::X * 3.0], 0.125),
            (
                vec![Vec3::X * 1.0, Vec3::X * 2.0, Vec3::X * 3.0, Vec3::X * 4.0],
                0.0625,
            ),
        ] {
            let (runtime, owner) = walled_fixture(Vec3::X * 6.0, &walls, true, clip.clone());
            assert_eq!(runtime.source_occlusion(owner), Some(occlusion));
            assert_eq!(
                runtime.source_lowpass(owner),
                Some(OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ)
            );
        }
    }
    #[test]
    fn far_occluded_source_keeps_lower_air_absorption_cutoff() {
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let (runtime, owner) = walled_fixture(Vec3::X * 1_000.0, &[Vec3::X * 500.0], true, clip);
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        let cutoff = runtime.source_lowpass(owner).unwrap();
        assert!(
            (700.0..750.0).contains(&cutoff),
            "air cutoff should win at 1 km: {cutoff}"
        );
        assert!(cutoff < OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
    }
    #[test]
    fn scene_reverb_adds_tail_for_spatial_and_non_spatial_sources() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let descriptor = AudioReverb {
            preset: None,
            room_size: [6.0, 3.0, 5.0],
            absorption: 0.4,
            wet: 0.6,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let expected = descriptor.settings().unwrap();
        for spatial in [false, true] {
            let (mut dry, _) = reverb_fixture(None, spatial, impulse.clone());
            let (mut wet, _) = reverb_fixture(Some(descriptor), spatial, impulse.clone());
            assert_eq!(dry.reverb(), None);
            assert_eq!(wet.reverb(), Some(expected));
            let mut dry_out = vec![[0.0; 2]; 4_800];
            let mut wet_out = vec![[0.0; 2]; 4_800];
            dry.render(&mut dry_out);
            wet.render(&mut wet_out);
            assert_eq!(wet_out[0], dry_out[0]);
            let dry_tail = channel_rms(&dry_out[1_000..], 0) + channel_rms(&dry_out[1_000..], 1);
            let wet_tail = channel_rms(&wet_out[1_000..], 0) + channel_rms(&wet_out[1_000..], 1);
            assert_eq!(dry_tail, 0.0);
            assert!(wet_tail > 1e-4, "spatial {spatial} tail {wet_tail}");
        }
    }
    #[test]
    fn wet_zero_scene_reverb_is_exact_bypass() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let zero = AudioReverb {
            wet: 0.0,
            ..AudioReverb::default()
        };
        let (mut dry, _) = reverb_fixture(None, false, impulse.clone());
        let (mut wet, _) = reverb_fixture(Some(zero), false, impulse.clone());
        assert_eq!(wet.reverb(), Some(zero.settings().unwrap()));
        let mut dry_out = vec![[0.0; 2]; 2_400];
        let mut wet_out = vec![[0.0; 2]; 2_400];
        dry.render(&mut dry_out);
        wet.render(&mut wet_out);
        assert_eq!(wet_out, dry_out);
    }
    #[test]
    fn reverb_config_changes_keep_voice_cursor_without_restart() {
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let reverb_node = scene.spawn(None, Transform::default()).unwrap();
        let initial = AudioReverb {
            preset: None,
            room_size: [4.0, 3.0, 5.0],
            absorption: 0.4,
            wet: 0.3,
            damping: 0.1,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        scene.insert_component(reverb_node, initial).unwrap();
        let clip = spatial_sine_clip(440.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.reverb(), Some(initial.settings().unwrap()));
        let mut output = vec![[0.0; 2]; 240];
        runtime.render(&mut output);
        let time_after_first = runtime.source_time(owner).unwrap();
        assert!(time_after_first > 0.0);
        let updated = AudioReverb {
            preset: None,
            room_size: [8.0, 4.0, 10.0],
            absorption: 0.6,
            wet: 0.8,
            damping: 0.7,
            pre_delay: 0.02,
            falloff: 1.5,
        };
        scene.insert_component(reverb_node, updated).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("reverb change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), Some(updated.settings().unwrap()));
        assert_eq!(runtime.reverb().unwrap().pre_delay, updated.pre_delay);
        assert_eq!(runtime.source_time(owner), Some(time_after_first));
        runtime.render(&mut output);
        let time_after_second = runtime.source_time(owner).unwrap();
        assert!(time_after_second > time_after_first);
        assert!((time_after_second - time_after_first - 240.0 / 48_000.0).abs() < 1e-4);
        scene.remove_subtree(reverb_node).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("reverb removal must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), None);
        assert_eq!(runtime.source_time(owner), Some(time_after_second));
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "validates all snapshot reverb fields including pre-delay bounds"
    )]
    fn invalid_snapshot_reverb_is_rejected() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.reverb, None);
        let clip = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        for invalid in [
            ReverbSettings {
                rt60_seconds: f32::NAN,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: voxy_audio::REVERB_MAX_RT60_SECONDS * 2.0,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 1.5,
                damping: 0.0,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: f32::NAN,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 1.5,
                pre_delay: 0.0,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: f32::NAN,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: -0.1,
            },
            ReverbSettings {
                rt60_seconds: 0.5,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.26,
            },
        ] {
            let mut broken = snapshot.clone();
            broken.reverb = Some(invalid);
            assert!(runtime.synchronize(&broken, |_| Ok(clip.clone())).is_err());
        }
        assert_eq!(runtime.reverb(), None);
        let mut valid = snapshot;
        let settings = ReverbSettings {
            rt60_seconds: 0.5,
            wet: 0.5,
            damping: 0.5,
            pre_delay: 0.02,
        };
        valid.reverb = Some(settings);
        runtime.synchronize(&valid, |_| Ok(clip.clone())).unwrap();
        assert_eq!(runtime.reverb(), Some(settings));
    }
    #[test]
    fn reverb_zones_recompute_selection_on_listener_motion_without_restart() {
        let mut scene = SceneGraph::new(5);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let a = AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.3,
            wet: 0.25,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let b = AudioReverb {
            preset: None,
            room_size: [4.0, 3.0, 5.0],
            absorption: 0.5,
            wet: 0.7,
            damping: 0.5,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let zone_a = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(zone_a, a).unwrap();
        let zone_b = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(zone_b, b).unwrap();
        let clip = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let mut output = vec![[0.0; 2]; 120];
        runtime.render(&mut output);
        let time = runtime.source_time(owner).unwrap();
        assert_eq!(runtime.reverb(), Some(a.settings().unwrap()));
        // 3.5 is inside both zones; the smaller zone B wins even though A is
        // active and was spawned first.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(3.5, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("zone selection change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), Some(b.settings().unwrap()));
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut output);
        let time = runtime.source_time(owner).unwrap();
        // 10.0 is outside both zones; no listener-containing zone means no reverb.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("zone selection change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), None);
        assert_eq!(runtime.source_time(owner), Some(time));
    }
    #[test]
    fn reverb_falloff_runtime_blends_and_updates_without_restart() {
        let mut scene = SceneGraph::new(3);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let zone = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.3,
            wet: 0.8,
            damping: 0.0,
            pre_delay: 0.01,
            falloff: 2.0,
        };
        scene.insert_component(zone, descriptor).unwrap();
        let clip = Clip::new(48_000, vec![[0.25; 2]; 48_000]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let outside = snapshot.reverb.expect("falloff blend");
        assert!((outside.wet - 0.4).abs() < 1e-6, "{outside:?}");
        assert_eq!(outside.pre_delay, 0.01);
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.reverb(), Some(outside));
        runtime.render(&mut [[0.0; 2]; 480]);
        let time = runtime.source_time(owner).unwrap();
        // Move inside the room: full wet, same cursor.
        scene.set_local(listener, Transform::default()).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("falloff/inside change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), Some(descriptor.settings().unwrap()));
        assert_eq!(runtime.source_time(owner), Some(time));
        // At x=6 the Euclidean outside distance equals falloff (t=1): dry None.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(6.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("falloff boundary change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.reverb(), None);
        // x=5.5 => t=0.75, smoothstep=0.84375, weight=0.15625, wet=0.125.
        scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(5.5, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("falloff blend change must not restart voice")
            })
            .unwrap();
        let blend = runtime.reverb().expect("falloff blend");
        assert!((blend.wet - 0.125).abs() < 1e-6, "{blend:?}");
        assert_eq!(blend.pre_delay, 0.01);
        assert_eq!(runtime.source_time(owner), Some(time));
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers runtime send application, dry-only send=0, local/sync changes, removal/readd and validation"
    )]
    fn reverb_send_runtime_scales_wet_and_updates_without_restart() {
        let build = |send: f32, with_reverb: bool| -> (SceneGraph, NodeId, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: false,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: send,
                        ..Default::default()
                    },
                )
                .unwrap();
            let zone = scene.spawn(None, Transform::default()).unwrap();
            if with_reverb {
                scene
                    .insert_component(
                        zone,
                        AudioReverb {
                            preset: None,
                            room_size: [8.0, 3.0, 10.0],
                            absorption: 0.3,
                            wet: 0.8,
                            damping: 0.0,
                            pre_delay: 0.0,
                            falloff: 0.0,
                        },
                    )
                    .unwrap();
            }
            (scene, owner, zone)
        };
        let clip = Clip::new(48_000, vec![[0.25; 2]; 48_000]).unwrap();
        let bits = |out: &[[f32; 2]]| -> Vec<u32> {
            out.iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        // send=0 on a fresh runtime is an exact dry-only path.
        let (scene_zero, owner_zero, _) = build(0.0, true);
        let (scene_dry, _, _) = build(0.0, false);
        let mut runtime_zero = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime_zero
            .synchronize(&extract_scene_audio(&scene_zero, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime_zero.source_reverb_send(owner_zero), Some(0.0));
        let mut runtime_dry = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime_dry
            .synchronize(&extract_scene_audio(&scene_dry, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let mut zero_out = vec![[0.0; 2]; 3_000];
        let mut dry_out = vec![[0.0; 2]; 3_000];
        runtime_zero.render(&mut zero_out);
        runtime_dry.render(&mut dry_out);
        assert_eq!(bits(&zero_out), bits(&dry_out));
        // Default/full send applies through sync and local setter without restart.
        let (mut scene, owner, _) = build(1.0, true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let full_send = runtime.source_reverb_send(owner);
        assert_eq!(full_send, Some(1.0));
        let voice = runtime.sources.get(&owner).unwrap().voice.unwrap();
        assert_eq!(runtime.mixer.reverb_send(voice), Some(1.0));
        runtime.render(&mut [[0.0; 2]; 480]);
        let time = runtime.source_time(owner).unwrap();
        // Local change applies without restarting or moving the cursor.
        assert!(runtime.set_source_reverb_send(owner, 0.5).unwrap());
        assert_eq!(runtime.source_reverb_send(owner), Some(0.5));
        assert_eq!(runtime.mixer.reverb_send(voice), Some(0.5));
        assert_eq!(runtime.source_time(owner), Some(time));
        for invalid in [f32::NAN, -0.1, 1.1] {
            assert!(runtime.set_source_reverb_send(owner, invalid).is_err());
        }
        assert_eq!(runtime.source_reverb_send(owner), Some(0.5));
        // Sync-driven descriptor change also updates without restart.
        let mut source = scene
            .component::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .clone();
        source.reverb_send = 0.25;
        scene.insert_component(owner, source.clone()).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("send change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.source_reverb_send(owner), Some(0.25));
        assert_eq!(runtime.mixer.reverb_send(voice), Some(0.25));
        assert_eq!(runtime.source_time(owner), Some(time));
        // Removal/readd applies the new descriptor send.
        scene.remove_component::<AudioSource>(owner).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("removal must not resolve a clip")
            })
            .unwrap();
        assert_eq!(runtime.source_reverb_send(owner), None);
        source.reverb_send = 0.75;
        scene.insert_component(owner, source).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_reverb_send(owner), Some(0.75));
        let readded_voice = runtime.sources.get(&owner).unwrap().voice.unwrap();
        assert_eq!(runtime.mixer.reverb_send(readded_voice), Some(0.75));
        // Absent owner requests are no-ops.
        let mut empty = SceneGraph::new(1);
        let missing = empty.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.set_source_reverb_send(missing, 0.5).unwrap());
        assert_eq!(runtime.source_reverb_send(missing), None);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers atmosphere-driven cutoff retune, Doppler speed changes and elapsed motion across hot/cold listeners"
    )]
    fn atmosphere_retunes_absorption_and_doppler_without_restart() {
        let build = |atmosphere: AudioListener| -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(listener, atmosphere).unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(10.0, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 100.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let clip = Clip::new(48_000, vec![[0.25; 2]; 48_000]).unwrap();
        let default_listener = AudioListener::default();
        let default_cutoff = air_absorption_lowpass_cutoff_hz_at(
            [0.0; 3],
            [10.0, 0.0, 0.0],
            1.0,
            20.0,
            50.0,
            101.325,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            default_cutoff.to_bits(),
            voxy_audio::air_absorption_lowpass_cutoff_hz([0.0; 3], [10.0, 0.0, 0.0], 1.0)
                .unwrap()
                .unwrap()
                .to_bits()
        );
        // Compare default vs hot vs cold atmosphere Doppler for identical motion.
        let mut dopplers = Vec::new();
        let mut receding_dopplers = Vec::new();
        for temperature in [20.0_f32, 40.0, -20.0] {
            let atmosphere = AudioListener {
                temperature_c: temperature,
                ..default_listener
            };
            let (mut scene, owner) = build(atmosphere);
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            let cutoff = runtime.source_lowpass(owner).unwrap();
            let expected_cutoff = air_absorption_lowpass_cutoff_hz_at(
                [0.0; 3],
                [10.0, 0.0, 0.0],
                1.0,
                temperature,
                50.0,
                101.325,
            )
            .unwrap()
            .unwrap();
            assert!(
                (cutoff - expected_cutoff).abs() < 1e-4,
                "{cutoff} vs {expected_cutoff}"
            );
            // Move source 10 -> 9 m in 0.1 s: radial approach velocity 10 m/s.
            scene
                .set_local(
                    owner,
                    Transform {
                        translation: Vec3::new(9.0, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            runtime
                .synchronize_at(&extract_scene_audio(&scene, 1).unwrap(), 0.1, |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            let speed = crate::atmospheric_speed_of_sound_m_s(temperature);
            let expected_doppler = crate::compute_doppler_pitch_shift(
                [9.0, 0.0, 0.0],
                [-10.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                speed,
            );
            let doppler = runtime.source_doppler_pitch(owner).unwrap();
            assert!((doppler - expected_doppler).abs() < 1e-6);
            dopplers.push(doppler);
            // Move back 9 -> 10 m in 0.1 s: radial receding velocity 10 m/s.
            scene
                .set_local(
                    owner,
                    Transform {
                        translation: Vec3::new(10.0, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            runtime
                .synchronize_at(&extract_scene_audio(&scene, 1).unwrap(), 0.1, |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            let expected_receding = crate::compute_doppler_pitch_shift(
                [10.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                speed,
            );
            let receding = runtime.source_doppler_pitch(owner).unwrap();
            assert!((receding - expected_receding).abs() < 1e-6);
            assert!(receding < 1.0);
            receding_dopplers.push(receding);
        }
        assert_eq!(
            dopplers[0],
            crate::compute_doppler_pitch_shift(
                [9.0, 0.0, 0.0],
                [-10.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                343.0,
            )
        );
        assert_ne!(dopplers[0], dopplers[1]);
        assert_ne!(dopplers[0], dopplers[2]);
        assert_eq!(
            receding_dopplers[0],
            crate::compute_doppler_pitch_shift(
                [10.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                343.0,
            )
        );
        assert_ne!(receding_dopplers[0], receding_dopplers[1]);
        assert_ne!(receding_dopplers[0], receding_dopplers[2]);
        // Changing atmosphere on a live runtime retunes cutoff/Doppler with no
        // voice restart and preserves the cursor.
        let (mut scene, owner) = build(default_listener);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(default_cutoff));
        runtime.render(&mut [[0.0; 2]; 240]);
        let time = runtime.source_time(owner).unwrap();
        let listener = scene
            .components::<AudioListener>()
            .next()
            .map(|(node, _)| node)
            .unwrap();
        let dry_air = AudioListener {
            temperature_c: 40.0,
            humidity_percent: 10.0,
            pressure_kpa: 80.0,
            ..Default::default()
        };
        scene.insert_component(listener, dry_air).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("atmosphere change must not restart voice")
            })
            .unwrap();
        let expected_cutoff =
            air_absorption_lowpass_cutoff_hz_at([0.0; 3], [10.0, 0.0, 0.0], 1.0, 40.0, 10.0, 80.0)
                .unwrap()
                .unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(expected_cutoff));
        assert_ne!(expected_cutoff, default_cutoff);
        assert_eq!(runtime.source_time(owner), Some(time));
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(9.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize_at(&extract_scene_audio(&scene, 1).unwrap(), 0.1, |_| {
                panic!("atmosphere/motion change must not restart voice")
            })
            .unwrap();
        let expected_doppler = crate::compute_doppler_pitch_shift(
            [9.0, 0.0, 0.0],
            [-10.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            crate::atmospheric_speed_of_sound_m_s(40.0),
        );
        assert!((runtime.source_doppler_pitch(owner).unwrap() - expected_doppler).abs() < 1e-6);
        assert_eq!(runtime.source_time(owner), Some(time));
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers left/right/front/back/center runtime impulse localization, atmosphere delay scaling and pan alignment"
    )]
    fn itd_runtime_impulse_localization_signs_and_center() {
        let impulse = {
            let mut frames = vec![[0.0; 2]; 64];
            frames[0] = [0.75, 0.75];
            Clip::new(48_000, frames).unwrap()
        };
        let fixture = |position: Vec3, atmosphere: AudioListener| -> (SceneAudioRuntime, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(listener, atmosphere).unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: false,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let snapshot = extract_scene_audio(&scene, 1).unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&snapshot, |_| Ok(impulse.clone()))
                .unwrap();
            (runtime, owner)
        };
        let first_nonzero = |frames: &[[f32; 2]], channel: usize| -> Option<usize> {
            frames.iter().position(|frame| frame[channel] != 0.0)
        };
        let fractional_delay = |itd: f32| -> f32 {
            let raw = (itd.abs() * 48_000.0)
                .min((voxy_audio::MAX_INTERAURAL_DELAY_SECONDS * 48_000.0).round());
            let nearest = raw.round();
            if (raw - nearest).abs() <= 1e-4 {
                nearest
            } else {
                raw
            }
        };
        let right_front = Vec3::new(5.0, 0.0, -5.0);
        let left_front = Vec3::new(-5.0, 0.0, -5.0);
        // Source front-right: azimuth +pi/4, strength 0.5, positive fractional
        // ITD; right gain > left, the near right ear leads untouched on frame 0,
        // and the far left ear is delayed (floor/ceil taps) and head-shadow
        // filtered, so its first nonzero sample is at floor(delay).
        let (mut runtime, owner) = fixture(right_front, AudioListener::default());
        let itd = runtime.source_itd(owner).unwrap();
        let expected_itd =
            crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0], 20.0);
        assert_eq!(itd.to_bits(), expected_itd.to_bits());
        assert!(itd > 0.0);
        let delay = fractional_delay(itd);
        let base = delay.floor() as usize;
        assert!(base > 0);
        let head_shadow = runtime.source_head_shadow(owner).unwrap();
        assert!((head_shadow - 0.5).abs() < 1e-6);
        assert_eq!(
            head_shadow.to_bits(),
            crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0])
                .to_bits()
        );
        let gains =
            voxy_audio::spatial_gains([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0], 8.0, 20.0)
                .unwrap();
        assert!(
            gains[1] > gains[0],
            "spatial_gains right gain must exceed left"
        );
        let mut out = vec![[0.0; 2]; 64];
        runtime.render(&mut out);
        let far_alpha = {
            let cutoff = voxy_audio::head_shadow_cutoff_hz(head_shadow).min(48_000.0 * 0.45);
            let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff) / 48_000.0;
            1.0 - (-omega).exp()
        };
        assert_eq!(first_nonzero(&out, 1), Some(0));
        assert_eq!(first_nonzero(&out, 0), Some(base));
        assert!(delay.fract() > 0.0);
        assert!((out[0][1] - 0.75 * gains[1]).abs() < 1e-6);
        assert!(out[1..].iter().all(|frame| frame[1] == 0.0));
        assert!(out[..base].iter().all(|frame| frame[0] == 0.0));
        let far_input_at_base = (1.0 - delay.fract()) * 0.75;
        let expected_far = ((far_alpha * f64::from(far_input_at_base)) as f32) * gains[0];
        assert!((out[base][0] - expected_far).abs() < 1e-6);
        // Source front-left mirrors it: negative fractional ITD, left gain >
        // right, near left ear leads untouched and far right is delayed/filtered.
        let (mut runtime, owner) = fixture(left_front, AudioListener::default());
        let itd = runtime.source_itd(owner).unwrap();
        assert!(itd < 0.0);
        let delay = fractional_delay(itd);
        let base = delay.floor() as usize;
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow.to_bits()
        );
        let gains =
            voxy_audio::spatial_gains([0.0; 3], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0], 8.0, 20.0)
                .unwrap();
        assert!(gains[0] > gains[1]);
        let mut out = vec![[0.0; 2]; 64];
        runtime.render(&mut out);
        assert_eq!(first_nonzero(&out, 0), Some(0));
        assert_eq!(first_nonzero(&out, 1), Some(base));
        assert!((out[0][0] - 0.75 * gains[0]).abs() < 1e-6);
        assert!(out[1..].iter().all(|frame| frame[0] == 0.0));
        assert!(out[..base].iter().all(|frame| frame[1] == 0.0));
        let expected_far = ((far_alpha * f64::from(far_input_at_base)) as f32) * gains[1];
        assert!((out[base][1] - expected_far).abs() < 1e-6);
        // Front and coincident sources have azimuth 0, exact zero ITD/head
        // shadow and level front-hemisphere pinna bypass: both ears get the
        // impulse on frame 0 with no tail.
        let mut front_impulse = [0.0_f32; 2];
        for position in [Vec3::new(0.0, 0.0, -5.0), Vec3::ZERO] {
            let (mut runtime, owner) = fixture(position, AudioListener::default());
            assert_eq!(runtime.source_itd(owner), Some(0.0));
            assert_eq!(runtime.source_head_shadow(owner), Some(0.0));
            assert_eq!(runtime.source_pinna_cutoff(owner), None);
            assert_eq!(
                runtime.source_itd(owner).unwrap().to_bits(),
                0.0_f32.to_bits()
            );
            let mut out = vec![[0.0; 2]; 64];
            runtime.render(&mut out);
            assert_eq!(first_nonzero(&out, 0), Some(0));
            assert_eq!(first_nonzero(&out, 1), Some(0));
            assert_eq!(out[0][0], out[0][1]);
            assert!(out[1..].iter().all(|frame| *frame == [0.0; 2]));
            if position.z < 0.0 {
                front_impulse = out[0];
            }
        }
        // Directly behind the listener keeps zero ITD/head shadow but the
        // front/back pinna cue applies: both ears are low-passed and now ring
        // past frame 0, distinguishing rear from front energy/spectrum.
        let (mut rear_runtime, rear_owner) =
            fixture(Vec3::new(0.0, 0.0, 5.0), AudioListener::default());
        assert_eq!(rear_runtime.source_itd(rear_owner), Some(0.0));
        assert_eq!(rear_runtime.source_head_shadow(rear_owner), Some(0.0));
        assert_eq!(
            rear_runtime.source_pinna_cutoff(rear_owner),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        let mut rear_out = vec![[0.0; 2]; 64];
        rear_runtime.render(&mut rear_out);
        assert_eq!(rear_out[0][0], rear_out[0][1]);
        assert_ne!(rear_out[0], front_impulse);
        assert!(rear_out[1..].iter().any(|frame| *frame != [0.0; 2]));
        // Listener atmosphere changes Woodworth's speed of sound without a
        // restart while head-shadow strength stays geometry-derived (0.5):
        // 60 degC shortens the 45-degree delay (floor 18 -> 17) and -50 degC
        // lengthens it (floor 18 -> 20).
        for (temperature, expected_base) in [(60.0_f32, 17_usize), (-50.0, 20)] {
            let atmosphere = AudioListener {
                temperature_c: temperature,
                ..AudioListener::default()
            };
            let (mut runtime, owner) = fixture(right_front, atmosphere);
            let itd = runtime.source_itd(owner).unwrap();
            let expected =
                crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0], temperature);
            assert_eq!(itd.to_bits(), expected.to_bits());
            assert_eq!(fractional_delay(itd).floor() as usize, expected_base);
            assert_eq!(runtime.source_head_shadow(owner), Some(0.5));
            let mut out = vec![[0.0; 2]; 64];
            runtime.render(&mut out);
            assert_eq!(first_nonzero(&out, 1), Some(0));
            assert_eq!(first_nonzero(&out, 0), Some(expected_base));
        }
    }
    #[test]
    fn head_shadow_runtime_attenuates_far_hf_monotonically_with_azimuth() {
        let clip = spatial_sine_clip(9_000.0, 4_800);
        let fixture = |angle_degrees: f32| -> (SceneAudioRuntime, NodeId) {
            let radians = angle_degrees.to_radians();
            let position = Vec3::new(radians.sin() * 10.0, 0.0, -radians.cos() * 10.0);
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        // Distance 10 m equals `near`, so air absorption is
                        // bypassed and only pan + head shadow shape the ears.
                        near: 10.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let snapshot = extract_scene_audio(&scene, 1).unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&snapshot, |_| Ok(clip.clone()))
                .unwrap();
            (runtime, owner)
        };
        let mut previous_far = f32::INFINITY;
        let mut previous_strength = -1.0_f32;
        for angle_degrees in [0.0_f32, 15.0, 30.0, 45.0, 60.0, 75.0] {
            let (mut runtime, owner) = fixture(angle_degrees);
            let radians = angle_degrees.to_radians();
            let expected_strength = crate::source_head_shadow_strength(
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [radians.sin() * 10.0, 0.0, -radians.cos() * 10.0],
            );
            let strength = runtime.source_head_shadow(owner).unwrap();
            assert_eq!(strength.to_bits(), expected_strength.to_bits());
            assert!(
                strength > previous_strength,
                "strength must rise with azimuth: {angle_degrees} deg: {strength}"
            );
            assert!((strength - angle_degrees / 90.0).abs() < 1e-5);
            let mut out = vec![[0.0; 2]; 4_800];
            runtime.render(&mut out);
            let far = channel_rms(&out[2_400..], 0);
            let near = channel_rms(&out[2_400..], 1);
            assert!(
                far < previous_far,
                "far 9 kHz RMS must fall with azimuth: {angle_degrees} deg: {far} !< {previous_far}"
            );
            if angle_degrees == 0.0 {
                // Center: zero strength, equal-power pan, no head shadow.
                assert_eq!(strength, 0.0);
                assert!((far - near).abs() < 1e-5, "{far} vs {near}");
            } else {
                assert!(
                    far < near,
                    "far ear must be quieter than near: {far} vs {near}"
                );
            }
            previous_far = far;
            previous_strength = strength;
        }
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers source crossing, atmosphere retune, local spatial/range overrides, removal/readd and cursor preservation"
    )]
    fn itd_runtime_crossing_and_local_overrides_without_restart() {
        let clip = spatial_sine_clip(440.0, 4_800);
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: true,
            near: 8.0,
            far: 20.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, source.clone()).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let itd_right = runtime.source_itd(owner).unwrap();
        assert!(itd_right > 0.0);
        let head_shadow_right = runtime.source_head_shadow(owner).unwrap();
        assert_eq!(
            head_shadow_right.to_bits(),
            crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0])
                .to_bits()
        );
        assert!((head_shadow_right - 0.5).abs() < 1e-6);
        runtime.render(&mut [[0.0; 2]; 240]);
        let time = runtime.source_time(owner).unwrap();
        let sync = |runtime: &mut SceneAudioRuntime, scene: &SceneGraph| {
            runtime
                .synchronize(&extract_scene_audio(scene, 1).unwrap(), |_| {
                    panic!("ITD geometry/atmosphere changes must not restart voices")
                })
                .unwrap();
        };
        // Narrower lateral angle lowers head-shadow strength (no restart/cursor loss).
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, -10.0));
        sync(&mut runtime, &scene);
        let narrowed = runtime.source_head_shadow(owner).unwrap();
        assert_eq!(
            narrowed.to_bits(),
            crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -10.0])
                .to_bits()
        );
        assert!(narrowed < head_shadow_right && narrowed > 0.2);
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut [[0.0; 2]; 120]);
        let time = runtime.source_time(owner).unwrap();
        // Right -> front (center) -> left crossing without restart or cursor loss.
        move_audio_node(&mut scene, owner, Vec3::new(0.0, 0.0, -5.0));
        sync(&mut runtime, &scene);
        assert_eq!(runtime.source_itd(owner), Some(0.0));
        assert_eq!(runtime.source_head_shadow(owner), Some(0.0));
        assert_eq!(runtime.source_head_shadow(owner), Some(0.0));
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut [[0.0; 2]; 120]);
        let time = runtime.source_time(owner).unwrap();
        assert!(time > 0.0);
        move_audio_node(&mut scene, owner, Vec3::new(-5.0, 0.0, -5.0));
        sync(&mut runtime, &scene);
        let itd_left = runtime.source_itd(owner).unwrap();
        assert!(itd_left < 0.0);
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut [[0.0; 2]; 120]);
        let time = runtime.source_time(owner).unwrap();
        // Hot atmosphere shrinks ITD magnitude without restarting.
        scene
            .insert_component(
                listener,
                AudioListener {
                    temperature_c: 60.0,
                    ..AudioListener::default()
                },
            )
            .unwrap();
        sync(&mut runtime, &scene);
        let hot_left = runtime.source_itd(owner).unwrap();
        assert!(hot_left < 0.0 && hot_left.abs() < itd_left.abs());
        assert_eq!(
            hot_left.to_bits(),
            crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0], 60.0).to_bits()
        );
        // Head shadow is geometry-only: atmosphere retune leaves it unchanged.
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        // Local spatial override clears/re-derives ITD; range changes leave it
        // unchanged; neither restarts the voice or moves the cursor.
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        assert_eq!(runtime.source_itd(owner), Some(0.0));
        assert_eq!(runtime.source_head_shadow(owner), Some(0.0));
        assert_eq!(runtime.source_time(owner), Some(time));
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        assert_eq!(
            runtime.source_itd(owner).unwrap().to_bits(),
            hot_left.to_bits()
        );
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        assert!(runtime.set_source_range(owner, 8.0, 20.0).unwrap());
        assert_eq!(
            runtime.source_itd(owner).unwrap().to_bits(),
            hot_left.to_bits()
        );
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        assert!(runtime.set_source_range(owner, 1.0, 20.0).unwrap());
        assert_eq!(
            runtime.source_itd(owner).unwrap().to_bits(),
            hot_left.to_bits()
        );
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut [[0.0; 2]; 120]);
        let time = runtime.source_time(owner).unwrap();
        // Remove/readd derives ITD for the new voice and cursor position.
        scene.remove_component::<AudioSource>(owner).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("removal must not resolve a clip")
            })
            .unwrap();
        assert_eq!(runtime.source_itd(owner), None);
        assert_eq!(runtime.source_head_shadow(owner), None);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, -5.0));
        scene.insert_component(owner, source).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let readded = runtime.source_itd(owner).unwrap();
        assert!(readded > 0.0);
        assert_eq!(
            readded.to_bits(),
            crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0], 60.0).to_bits()
        );
        assert_eq!(
            runtime.source_head_shadow(owner).unwrap().to_bits(),
            head_shadow_right.to_bits()
        );
        assert!(runtime.source_time(owner).unwrap() < time);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers non-spatial and listenerless zero ITD, zero delay memory/checkpoint wire, and listener add"
    )]
    fn itd_non_spatial_listenerless_and_legacy_zero() {
        let impulse = {
            let mut frames = vec![[0.0; 2]; 32];
            frames[0] = [0.75, 0.75];
            Clip::new(48_000, frames).unwrap()
        };
        // Non-spatial source at an off-axis position: exact zero ITD and no
        // delay memory, with the impulse at both ears on frame 0.
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 20.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(impulse.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_itd(owner), Some(0.0));
        let mut out = vec![[0.0; 2]; 32];
        runtime.render(&mut out);
        assert_eq!(out[0], [0.75, 0.75]);
        assert!(out[1..].iter().all(|frame| *frame == [0.0; 2]));
        let saved = runtime
            .checkpoint(
                |node| (node == owner).then(|| voxy_scene::ObjectId("source".into())),
                |_| Some("tone".into()),
                65_536,
            )
            .unwrap()
            .to_json(65_536)
            .unwrap();
        let wire: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(wire["mixer"]["voices"][0]["itd"], 0);
        assert!(wire["mixer"]["voices"][0].get("itd_delay").is_none());
        assert_eq!(wire["mixer"]["voices"][0]["head_shadow"], 0);
        assert!(wire["mixer"]["voices"][0].get("head_shadow_side").is_none());
        assert!(
            wire["mixer"]["voices"][0]
                .get("head_shadow_state")
                .is_none()
        );
        // Spatial source without a listener: paused, zero ITD, no delay memory;
        // adding the listener derives ITD and plays.
        let mut scene = SceneGraph::new(2);
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                source,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial: true,
                    near: 8.0,
                    far: 20.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(impulse.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_itd(source), Some(0.0));
        assert_eq!(runtime.source_head_shadow(source), Some(0.0));
        let mut silent = vec![[1.0; 2]; 8];
        runtime.render(&mut silent);
        assert!(silent.iter().all(|frame| *frame == [0.0; 2]));
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("adding a listener must not restart the paused voice")
            })
            .unwrap();
        let itd = runtime.source_itd(source).unwrap();
        assert!(itd > 0.0);
        assert_eq!(
            runtime.source_head_shadow(source).unwrap().to_bits(),
            crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0])
                .to_bits()
        );
        let mut out = vec![[0.0; 2]; 32];
        runtime.render(&mut out);
        assert!(out.iter().flatten().any(|sample| *sample != 0.0));
    }
    #[test]
    fn directional_cone_runtime_gain_follows_inner_outer_and_smoothstep() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        for (angle, expected) in [
            (0.0, 1.0),
            (30.0, 1.0),
            (60.0, 0.625),
            (90.0, 0.25),
            (120.0, 0.25),
        ] {
            let (mut wet, owner) = cone_fixture(
                angle,
                Some(cone),
                true,
                true,
                false,
                None,
                impulse.clone(),
                false,
            );
            let (mut dry, _) =
                cone_fixture(angle, None, true, true, false, None, impulse.clone(), false);
            assert!(
                (wet.source_cone_gain(owner).unwrap() - expected).abs() < 1e-5,
                "{angle}"
            );
            let mut wet_out = [[0.0; 2]; 16];
            let mut dry_out = [[0.0; 2]; 16];
            wet.render(&mut wet_out);
            dry.render(&mut dry_out);
            let left_ratio = wet_out[0][0] / dry_out[0][0];
            assert!(
                (left_ratio - expected).abs() < 1e-4,
                "{angle}: {left_ratio}"
            );
            if dry_out[0][1].abs() > 1e-9 {
                let right_ratio = wet_out[0][1] / dry_out[0][1];
                assert!(
                    (right_ratio - left_ratio).abs() < 1e-4,
                    "{angle}: {right_ratio} vs {left_ratio}"
                );
            }
        }
        let full = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 360.0,
            outer_gain: 0.25,
        };
        let (mut wet, owner) = cone_fixture(
            180.0,
            Some(full),
            true,
            true,
            false,
            None,
            impulse.clone(),
            false,
        );
        let (mut dry, _) = cone_fixture(180.0, None, true, true, false, None, impulse, false);
        assert_eq!(wet.source_cone_gain(owner), Some(1.0));
        let mut wet_out = [[0.0; 2]; 16];
        let mut dry_out = [[0.0; 2]; 16];
        wet.render(&mut wet_out);
        dry.render(&mut dry_out);
        assert_eq!(wet_out, dry_out);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "combines cone, occlusion, air low-pass and reverb routing in one fixture"
    )]
    fn directional_cone_combines_with_occlusion_air_lowpass_and_reverb() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        let expected_cone = 0.625_f32;
        let (mut clear, clear_owner) =
            cone_fixture(60.0, None, true, true, false, None, impulse.clone(), false);
        let (mut clear_coned, clear_coned_owner) = cone_fixture(
            60.0,
            Some(cone),
            true,
            true,
            false,
            None,
            impulse.clone(),
            false,
        );
        let (mut occluded, occluded_owner) =
            cone_fixture(60.0, None, true, true, true, None, impulse.clone(), false);
        let (mut coned, coned_owner) = cone_fixture(
            60.0,
            Some(cone),
            true,
            true,
            true,
            None,
            impulse.clone(),
            false,
        );
        let reverb = AudioReverb {
            preset: None,
            room_size: [6.0, 3.0, 5.0],
            absorption: 0.4,
            wet: 0.5,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let (mut reverbed, reverbed_owner) = cone_fixture(
            60.0,
            Some(cone),
            true,
            true,
            true,
            Some(reverb),
            impulse,
            false,
        );
        assert_eq!(clear.source_occlusion(clear_owner), Some(1.0));
        assert_eq!(clear_coned.source_occlusion(clear_coned_owner), Some(1.0));
        assert_eq!(occluded.source_occlusion(occluded_owner), Some(0.5));
        assert_eq!(coned.source_occlusion(coned_owner), Some(0.5));
        assert_eq!(reverbed.source_occlusion(reverbed_owner), Some(0.5));
        assert!(
            (clear_coned.source_cone_gain(clear_coned_owner).unwrap() - expected_cone).abs() < 1e-5
        );
        assert!((coned.source_cone_gain(coned_owner).unwrap() - expected_cone).abs() < 1e-5);
        assert!((reverbed.source_cone_gain(reverbed_owner).unwrap() - expected_cone).abs() < 1e-5);
        // Cone never changes the occlusion/air low-pass; occlusion does.
        assert_eq!(
            clear.source_lowpass(clear_owner),
            clear_coned.source_lowpass(clear_coned_owner)
        );
        assert_eq!(
            occluded.source_lowpass(occluded_owner),
            coned.source_lowpass(coned_owner)
        );
        assert_eq!(
            coned.source_lowpass(coned_owner),
            reverbed.source_lowpass(reverbed_owner)
        );
        let clear_cutoff = clear.source_lowpass(clear_owner).unwrap();
        let occluded_cutoff = coned.source_lowpass(coned_owner).unwrap();
        assert!(
            occluded_cutoff < clear_cutoff,
            "{occluded_cutoff} !< {clear_cutoff}"
        );
        // The source at the origin is on the +60-degree listener's left
        // (lateral delta is negative), so the left ear leads at frame 0 and the
        // ITD-delayed right ear carries the same impulse at the rounded
        // Woodworth delay (captured before the one-shot voice finishes).
        let itd = clear.source_itd(clear_owner).unwrap();
        assert!(itd < 0.0);
        let delayed_right = (itd.abs() * 48_000.0).round() as usize;
        assert!(delayed_right > 0);
        let mut clear_out = vec![[0.0; 2]; 4_800];
        let mut clear_coned_out = vec![[0.0; 2]; 4_800];
        let mut occluded_out = vec![[0.0; 2]; 4_800];
        let mut coned_out = vec![[0.0; 2]; 4_800];
        let mut reverbed_out = vec![[0.0; 2]; 4_800];
        clear.render(&mut clear_out);
        clear_coned.render(&mut clear_coned_out);
        occluded.render(&mut occluded_out);
        coned.render(&mut coned_out);
        reverbed.render(&mut reverbed_out);
        // Pan and cone/occlusion scaling are preserved on both ears at their
        // arrival frames.
        let clear_left = clear_out[0][0];
        let clear_right = clear_out[delayed_right][1];
        assert_eq!(clear_out[0][1], 0.0);
        // The source is behind the listener relative to the default listener
        // facing, so the pinna cue filters the near left ear too; at the far
        // arrival frame its tail is small and finite instead of exactly zero.
        assert!(clear_out[delayed_right][0].is_finite());
        assert!(clear_out[delayed_right][0].abs() < clear_left.abs());
        assert!(clear_left.abs() > 1e-6 && clear_right.abs() > 1e-6);
        assert!((clear_coned_out[0][0] / clear_left - expected_cone).abs() < 1e-4);
        assert!((clear_coned_out[delayed_right][1] / clear_right - expected_cone).abs() < 1e-4);
        assert!((coned_out[0][0] / occluded_out[0][0] - expected_cone).abs() < 1e-4);
        assert!(
            (coned_out[delayed_right][1] / occluded_out[delayed_right][1] - expected_cone).abs()
                < 1e-4
        );
        // Reverb is post-mix: the dry first frame equals the no-reverb cone path,
        // while the wet tail appears after the impulse.
        assert_eq!(reverbed_out[0], coned_out[0]);
        assert_eq!(reverbed.reverb(), Some(reverb.settings().unwrap()));
        let dry_tail = channel_rms(&coned_out[100..], 0) + channel_rms(&coned_out[100..], 1);
        let wet_tail = channel_rms(&reverbed_out[100..], 0) + channel_rms(&reverbed_out[100..], 1);
        assert!(dry_tail < 1e-3, "{dry_tail}");
        assert!(wet_tail > dry_tail * 10.0, "{wet_tail} vs {dry_tail}");
        assert!(wet_tail > 1e-5, "{wet_tail}");
    }
    #[test]
    fn directional_cone_reapplies_on_local_spatial_and_range_overrides() {
        let clip = spatial_sine_clip(440.0, 4_800);
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        let (mut runtime, owner) =
            cone_fixture(180.0, Some(cone), true, true, false, None, clip, true);
        assert!((runtime.source_cone_gain(owner).unwrap() - 0.25).abs() < 1e-5);
        let mut output = vec![[0.0; 2]; 240];
        runtime.render(&mut output);
        let time = runtime.source_time(owner).unwrap();
        assert!(output.iter().flatten().any(|sample| sample.abs() > 1e-4));
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        assert_eq!(runtime.source_cone_gain(owner), Some(1.0));
        assert_eq!(runtime.source_spatial(owner), Some(false));
        runtime.render(&mut output);
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        assert!((runtime.source_cone_gain(owner).unwrap() - 0.25).abs() < 1e-5);
        assert!(runtime.source_time(owner).unwrap() > time);
        assert!(runtime.set_source_range(owner, 2.0, 10.0).unwrap());
        assert_eq!(runtime.source_range(owner), Some((2.0, 10.0)));
        assert!((runtime.source_cone_gain(owner).unwrap() - 0.25).abs() < 1e-5);
        runtime.render(&mut output);
        assert!(runtime.source_time(owner).unwrap() > time);
    }
    #[test]
    fn directional_cone_ignores_non_spatial_and_listenerless_sources() {
        let impulse = Clip::new(48_000, vec![[0.5; 2]]).unwrap();
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        let (mut non_spatial, owner) = cone_fixture(
            180.0,
            Some(cone),
            false,
            true,
            false,
            None,
            impulse.clone(),
            false,
        );
        let (mut non_spatial_control, _) = cone_fixture(
            180.0,
            None,
            false,
            true,
            false,
            None,
            impulse.clone(),
            false,
        );
        assert_eq!(non_spatial.source_cone_gain(owner), Some(1.0));
        let mut a = [[0.0; 2]; 16];
        let mut b = [[0.0; 2]; 16];
        non_spatial.render(&mut a);
        non_spatial_control.render(&mut b);
        assert_eq!(a, b);
        let (mut listenerless, owner) = cone_fixture(
            180.0,
            Some(cone),
            true,
            false,
            false,
            None,
            impulse.clone(),
            true,
        );
        let (mut listenerless_control, _) =
            cone_fixture(180.0, None, true, false, false, None, impulse, true);
        assert_eq!(listenerless.source_cone_gain(owner), Some(1.0));
        let mut a = [[0.0; 2]; 16];
        let mut b = [[0.0; 2]; 16];
        listenerless.render(&mut a);
        listenerless_control.render(&mut b);
        assert_eq!(a, b);
    }
    #[test]
    fn directional_cone_invalid_forward_falls_back_and_invalid_cone_rejects() {
        let mut scene = SceneGraph::new(3);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                source,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        scene.insert_component(source, cone).unwrap();
        let clip = spatial_sine_clip(440.0, 4_800);
        let mut snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].cone, Some(cone));
        assert_eq!(snapshot.sources[0].forward, Some([0.0, 0.0, -1.0]));
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert!((runtime.source_cone_gain(source).unwrap() - 0.25).abs() < 1e-5);
        for forward in [
            None,
            Some([0.0, 0.0, 0.0]),
            Some([f32::NAN, 0.0, -1.0]),
            Some([f32::INFINITY, 0.0, 0.0]),
        ] {
            snapshot.sources[0].forward = forward;
            runtime
                .synchronize(&snapshot, |_| Ok(clip.clone()))
                .unwrap();
            assert_eq!(runtime.source_cone_gain(source), Some(1.0), "{forward:?}");
        }
        let mut output = vec![[0.0; 2]; 240];
        runtime.render(&mut output);
        assert!(output.iter().flatten().any(|sample| sample.abs() > 1e-4));
        snapshot.sources[0].cone = Some(AudioCone {
            inner_cone_degrees: 181.0,
            outer_cone_degrees: 180.0,
            outer_gain: 0.5,
        });
        assert!(
            runtime
                .synchronize(&snapshot, |_| Ok(clip.clone()))
                .is_err()
        );
        assert_eq!(runtime.source_cone_gain(source), Some(1.0));
    }
    #[test]
    fn directional_cone_and_occlusion_recompute_without_restarting_voice() {
        let mut scene = SceneGraph::new(5);
        let listener = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let cone = AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        scene.insert_component(owner, cone).unwrap();
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 1.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.5, 0.5, 0.1],
                },
            )
            .unwrap();
        let clip = spatial_sine_clip(440.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert!((runtime.source_cone_gain(owner).unwrap() - 0.25).abs() < 1e-5);
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        let mut output = vec![[0.0; 2]; 240];
        runtime.render(&mut output);
        let time = runtime.source_time(owner).unwrap();
        assert!(output.iter().flatten().any(|sample| sample.abs() > 1e-4));
        scene
            .set_local(
                owner,
                Transform {
                    rotation: glam::Quat::from_rotation_y(std::f32::consts::PI),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("cone change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.source_cone_gain(owner), Some(1.0));
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        assert_eq!(runtime.source_time(owner), Some(time));
        runtime.render(&mut output);
        scene.remove_subtree(wall).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("wall change must not restart voice")
            })
            .unwrap();
        assert_eq!(runtime.source_occlusion(owner), Some(1.0));
        assert_eq!(runtime.source_cone_gain(owner), Some(1.0));
        assert!(runtime.source_time(owner).unwrap() > time);
    }
    #[test]
    fn non_spatial_source_is_unaffected_by_walls() {
        let clip = Clip::new(48_000, vec![[0.2, 0.4]]).unwrap();
        let (mut runtime, owner) = walled_fixture(Vec3::X * 4.0, &[Vec3::X * 2.0], false, clip);
        assert_eq!(runtime.source_occlusion(owner), Some(1.0));
        assert_eq!(runtime.source_lowpass(owner), None);
        let mut output = [[0.0; 2]; 4];
        runtime.render(&mut output);
        assert_eq!(output, [[0.2, 0.4]; 4]);
    }
    #[test]
    fn malformed_collider_falls_back_to_unity_occlusion_in_runtime() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.0, 1.0, 1.0],
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].occlusion_gain, 1.0);
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_occlusion(owner), Some(1.0));
        let mut output = vec![[0.0; 2]; 128];
        runtime.render(&mut output);
        let attenuation = (10.0 - 4.0) / (10.0 - 1.0);
        assert!((output[127][1] - 0.25 * attenuation).abs() < 1e-5);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers front/back/elevation pinna spectra, low-frequency preservation and bypass cases in one fixture"
    )]
    fn pinna_cue_front_back_elevation_spectra_and_center_bypass() {
        let high = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 8_000.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let low = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 200.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let render = |position: Vec3, clip: Clip| -> (SceneAudioRuntime, NodeId, Vec<[f32; 2]>) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            let mut out = vec![[0.0; 2]; 4_800];
            runtime.render(&mut out);
            (runtime, owner, out)
        };
        let rms = |frames: &[[f32; 2]], channel: usize| -> f32 {
            let sum: f64 = frames[1_200..]
                .iter()
                .map(|frame| f64::from(frame[channel]).powi(2))
                .sum();
            (sum / (frames.len() - 1_200) as f64).sqrt() as f32
        };
        let (front, front_owner, front_high) = render(Vec3::new(0.0, 0.0, -5.0), high.clone());
        let (back, back_owner, back_high) = render(Vec3::new(0.0, 0.0, 5.0), high.clone());
        let (above, above_owner, above_high) = render(Vec3::new(0.0, 5.0, 0.0), high.clone());
        let (below, below_owner, below_high) = render(Vec3::new(0.0, -5.0, 0.0), high.clone());
        assert_eq!(front.source_pinna_cutoff(front_owner), None);
        assert_eq!(
            back.source_pinna_cutoff(back_owner),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        assert_eq!(
            above.source_pinna_cutoff(above_owner),
            Some(voxy_audio::PINNA_ELEVATION_ABOVE_CUTOFF_HZ)
        );
        assert_eq!(
            below.source_pinna_cutoff(below_owner),
            Some(voxy_audio::PINNA_ELEVATION_BELOW_CUTOFF_HZ)
        );
        let back_cue = back.source_pinna_cue(back_owner).unwrap();
        assert_eq!(back_cue.notch_depth, voxy_audio::PINNA_NOTCH_MAX_DEPTH);
        assert_eq!(back_cue.elevation_itd_seconds, 0.0);
        assert_eq!(back_cue.elevation_ild_db, 0.0);
        let above_cue = above.source_pinna_cue(above_owner).unwrap();
        assert_eq!(above_cue.notch_depth, 0.0);
        assert!(
            (above_cue.elevation_itd_seconds - voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS).abs()
                < 1e-9
        );
        assert_eq!(above_cue.elevation_ild_db, 0.0);
        let below_cue = below.source_pinna_cue(below_owner).unwrap();
        assert_eq!(below_cue.notch_depth, 0.0);
        assert!(
            (below_cue.elevation_itd_seconds + voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS).abs()
                < 1e-9
        );
        assert_eq!(below_cue.elevation_ild_db, 0.0);
        // Front bypasses; back, above and below attenuate 8 kHz; below is
        // stronger than above and all are stronger than front.
        let front_energy = rms(&front_high, 0);
        let back_energy = rms(&back_high, 0);
        let above_energy = rms(&above_high, 0);
        let below_energy = rms(&below_high, 0);
        assert!(
            front_energy > above_energy
                && above_energy > below_energy
                && below_energy > back_energy,
            "front {front_energy} above {above_energy} below {below_energy} back {back_energy}"
        );
        // Front and level-rear (center azimuth, zero elevation) keep equal ear
        // energy; overhead/underfoot ITD delays one ear fractionally, so their
        // steady-state RMS differs slightly rather than bit-exactly.
        for out in [&front_high, &back_high] {
            assert_eq!(rms(out, 0), rms(out, 1));
        }
        for out in [&above_high, &below_high] {
            let left = rms(out, 0);
            let right = rms(out, 1);
            assert!(
                (left - right).abs() / left.max(right) < 0.2,
                "elevation ears {left} vs {right}"
            );
        }
        // Front/back notch: a 4.8 kHz tone on the rear source is attenuated far
        // more than the same level 8 kHz tone relative to the front bypass.
        let notch = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 4_800.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let (_, _, front_notch) = render(Vec3::new(0.0, 0.0, -5.0), notch.clone());
        let (_, _, back_notch) = render(Vec3::new(0.0, 0.0, 5.0), notch);
        let high_ratio = back_energy / front_energy;
        let notch_ratio = rms(&back_notch, 0) / rms(&front_notch, 0);
        assert!(
            notch_ratio < high_ratio * 0.6,
            "notch ratio {notch_ratio} !< high ratio {high_ratio} * 0.6"
        );
        // Low frequency sees little pinna loss; front and back stay close.
        let (_, _, front_low) = render(Vec3::new(0.0, 0.0, -5.0), low.clone());
        let (_, _, back_low) = render(Vec3::new(0.0, 0.0, 5.0), low);
        let low_ratio = rms(&back_low, 0) / rms(&front_low, 0);
        assert!(low_ratio > 0.96, "low ratio {low_ratio}");
        // Center/coincident and side sources bypass the pinna cue.
        let (center, center_owner, _) = render(Vec3::ZERO, high.clone());
        let (side, side_owner, _) = render(Vec3::new(5.0, 0.0, 0.0), high.clone());
        assert_eq!(center.source_pinna_cutoff(center_owner), None);
        assert_eq!(side.source_pinna_cutoff(side_owner), None);
        // Non-spatial and listenerless sources bypass.
        let mut scene = SceneGraph::new(2);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 20.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let mut non_spatial = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        non_spatial
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(high.clone())
            })
            .unwrap();
        assert_eq!(non_spatial.source_pinna_cutoff(owner), None);
        scene.set_active(listener, false).unwrap();
        let mut listenerless = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        listenerless
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(high.clone())
            })
            .unwrap();
        assert_eq!(listenerless.source_pinna_cutoff(owner), None);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers elevation ITD impulse order, lateral ILD channel ratios and center/front bypass in one fixture"
    )]
    fn pinna_elevation_itd_and_lateral_ild_shape_impulse_and_tone() {
        let build = |position: Vec3, clip: Clip, frames: usize| {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            let mut out = vec![[0.0; 2]; frames];
            runtime.render(&mut out);
            (runtime, owner, out)
        };
        let first = |frames: &[[f32; 2]], channel: usize| -> Option<usize> {
            frames.iter().position(|frame| frame[channel] != 0.0)
        };
        let impulse = Clip::new(48_000, vec![[0.5, 0.5]]).unwrap();
        // Level front and coincident center bypass every pinna component.
        let (front, front_owner, front_out) = build(Vec3::new(0.0, 0.0, -5.0), impulse.clone(), 64);
        assert_eq!(front.source_pinna_cue(front_owner), None);
        assert_eq!(front.source_itd(front_owner), Some(0.0));
        assert_eq!(
            (first(&front_out, 0), first(&front_out, 1)),
            (Some(0), Some(0))
        );
        assert_eq!(front_out[0][0], front_out[0][1]);
        let (center, center_owner, center_out) = build(Vec3::ZERO, impulse.clone(), 64);
        assert_eq!(center.source_pinna_cue(center_owner), None);
        assert_eq!(
            (first(&center_out, 0), first(&center_out, 1)),
            (Some(0), Some(0))
        );
        // Overhead: positive elevation ITD delays the left (far) ear; underfoot
        // reverses the sign so the right ear lags. No vertical ILD at center.
        let (above, above_owner, above_out) = build(Vec3::new(0.0, 5.0, 0.0), impulse.clone(), 64);
        let above_itd = above.source_itd(above_owner).unwrap();
        assert!(
            (above_itd - voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS).abs() < 1e-8,
            "above itd {above_itd}"
        );
        assert_eq!(first(&above_out, 1), Some(0));
        let above_left = first(&above_out, 0).unwrap();
        assert!(above_left > 0 && above_left < 8, "left first {above_left}");
        let above_cue = above.source_pinna_cue(above_owner).unwrap();
        assert_eq!(above_cue.elevation_ild_db, 0.0);
        assert_eq!(above_cue.notch_depth, 0.0);
        let (below, below_owner, below_out) = build(Vec3::new(0.0, -5.0, 0.0), impulse, 64);
        let below_itd = below.source_itd(below_owner).unwrap();
        assert!(
            (below_itd + voxy_audio::PINNA_ELEVATION_ITD_MAX_SECONDS).abs() < 1e-8,
            "below itd {below_itd}"
        );
        assert_eq!(first(&below_out, 0), Some(0));
        let below_right = first(&below_out, 1).unwrap();
        assert!(
            below_right > 0 && below_right < 8,
            "right first {below_right}"
        );
        assert_eq!(
            below
                .source_pinna_cue(below_owner)
                .unwrap()
                .elevation_ild_db,
            0.0
        );

        // Low 200 Hz tone isolates ILD: head-shadow and cutoff are nearly flat
        // there, while the ±1.5·elevation dB ear attenuation stays measurable.
        let low = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 200.0 / 48_000.0).sin() * 0.7;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let rms = |frames: &[[f32; 2]], channel: usize| -> f32 {
            let sum: f64 = frames[1_200..]
                .iter()
                .map(|frame| f64::from(frame[channel]).powi(2))
                .sum();
            (sum / (frames.len() - 1_200) as f64).sqrt() as f32
        };
        let render_low = |position: Vec3| -> (SceneAudioRuntime, NodeId, Vec<[f32; 2]>) {
            build(position, low.clone(), 4_800)
        };
        let (above_center, above_center_owner, above_center_low) =
            render_low(Vec3::new(0.0, 5.0, 0.0));
        assert_eq!(
            above_center
                .source_pinna_cue(above_center_owner)
                .unwrap()
                .elevation_ild_db,
            0.0
        );
        let center_ratio = rms(&above_center_low, 0) / rms(&above_center_low, 1);
        assert!(
            (center_ratio - 1.0).abs() < 0.02,
            "center ratio {center_ratio}"
        );

        let (above_right, above_right_owner, above_right_low) =
            render_low(Vec3::new(5.0, 5.0, 0.0));
        let (below_right, below_right_owner, below_right_low) =
            render_low(Vec3::new(5.0, -5.0, 0.0));
        let above_right_cue = above_right.source_pinna_cue(above_right_owner).unwrap();
        let below_right_cue = below_right.source_pinna_cue(below_right_owner).unwrap();
        assert!(above_right_cue.elevation_ild_db > 0.9);
        assert!(below_right_cue.elevation_ild_db < -0.9);
        let above_right_ratio = rms(&above_right_low, 0) / rms(&above_right_low, 1);
        let below_right_ratio = rms(&below_right_low, 0) / rms(&below_right_low, 1);
        assert!(
            above_right_ratio < below_right_ratio * 0.9,
            "above-right {above_right_ratio} vs below-right {below_right_ratio}"
        );
        // Mirror side: ILD selects the opposite ear; signed cue magnitude stays
        // elevation-driven and the runtime uses azimuth sign for near/far.
        let (above_left, above_left_owner, above_left_low) = render_low(Vec3::new(-5.0, 5.0, 0.0));
        let (below_left, below_left_owner, below_left_low) = render_low(Vec3::new(-5.0, -5.0, 0.0));
        assert_eq!(
            above_left
                .source_pinna_cue(above_left_owner)
                .unwrap()
                .elevation_ild_db,
            above_right_cue.elevation_ild_db
        );
        assert_eq!(
            below_left
                .source_pinna_cue(below_left_owner)
                .unwrap()
                .elevation_ild_db,
            below_right_cue.elevation_ild_db
        );
        let above_left_ratio = rms(&above_left_low, 1) / rms(&above_left_low, 0);
        let below_left_ratio = rms(&below_left_low, 1) / rms(&below_left_low, 0);
        assert!(
            above_left_ratio < below_left_ratio * 0.9,
            "above-left {above_left_ratio} vs below-left {below_left_ratio}"
        );
        // Level lateral sources bypass pinna entirely and anchor the pan/head-
        // shadow-only ratio: above attenuates the far ear further, below moves
        // the attenuation to the near ear. (5, 0, -5) is level front-right
        // diagonal with the same azimuth/pan/ITD/head-shadow as (5, ±5, 0), so
        // pinna fully bypasses and the ratio isolates the elevation ILD.
        let (level_right, level_right_owner, level_right_low) =
            render_low(Vec3::new(5.0, 0.0, -5.0));
        assert_eq!(level_right.source_pinna_cue(level_right_owner), None);
        let level_right_ratio = rms(&level_right_low, 0) / rms(&level_right_low, 1);
        assert!(
            above_right_ratio < level_right_ratio * 0.98,
            "above-right {above_right_ratio} vs level {level_right_ratio}"
        );
        assert!(
            below_right_ratio > level_right_ratio * 1.02,
            "below-right {below_right_ratio} vs level {level_right_ratio}"
        );
        let (level_left, level_left_owner, level_left_low) = render_low(Vec3::new(-5.0, 0.0, -5.0));
        assert_eq!(level_left.source_pinna_cue(level_left_owner), None);
        let level_left_ratio = rms(&level_left_low, 1) / rms(&level_left_low, 0);
        assert!(
            above_left_ratio < level_left_ratio * 0.98,
            "above-left {above_left_ratio} vs level {level_left_ratio}"
        );
        assert!(
            below_left_ratio > level_left_ratio * 1.02,
            "below-left {below_left_ratio} vs level {level_left_ratio}"
        );
        // Elevation ITD shifts the lateral total in opposite directions: the
        // above source's positive offset is larger than the below source's.
        let above_right_itd = above_right.source_itd(above_right_owner).unwrap();
        let below_right_itd = below_right.source_itd(below_right_owner).unwrap();
        assert!(
            above_right_itd - below_right_itd > 0.000_16,
            "lateral elevation ITD above={above_right_itd} below={below_right_itd}"
        );
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers voxel muffle/amplitude, deactivation/rederivation and cursor continuity in one fixture"
    )]
    fn voxel_occlusion_applies_muffle_and_rederives_without_restart() {
        let clip = Clip::new(48_000, vec![[0.25; 2]; 4_800]).unwrap();
        let build = |with_voxel: bool| -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.5, 0.5, 0.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(4.5, 0.5, 4.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            if with_voxel {
                let cell = scene
                    .spawn(
                        None,
                        Transform {
                            translation: Vec3::new(2.5, 0.5, 2.5),
                            ..Transform::default()
                        },
                    )
                    .unwrap();
                scene.insert_component(cell, crate::VoxelCell {}).unwrap();
                scene
                    .insert_component(
                        cell,
                        BoxCollider {
                            half_extents: [0.5; 3],
                        },
                    )
                    .unwrap();
            }
            (scene, owner)
        };
        let expected = 10.0_f32.powf(-crate::VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let (clear_scene, clear_owner) = build(false);
        let mut clear = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        clear
            .synchronize(&extract_scene_audio(&clear_scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let (mut scene, owner) = build(true);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert!((runtime.source_occlusion(owner).unwrap() - expected).abs() < 1e-5);
        let muffle = runtime.source_lowpass(owner).unwrap();
        let expected_muffle = voxy_audio::occlusion_muffle_cutoff_hz(expected).unwrap();
        let air_cutoff = clear.source_lowpass(clear_owner);
        let expected_cutoff = match air_cutoff {
            Some(air) => air.min(expected_muffle.unwrap()),
            None => expected_muffle.unwrap(),
        };
        assert!(
            (muffle - expected_cutoff).abs() < 1e-2,
            "muffle {muffle} vs {expected_cutoff} (air {air_cutoff:?}, muffle {expected_muffle:?})"
        );
        let mut clear_out = vec![[0.0; 2]; 4_800];
        let mut voxel_out = clear_out.clone();
        clear.render(&mut clear_out);
        runtime.render(&mut voxel_out);
        for channel in 0..2 {
            let ratio = voxel_out[4_700][channel] / clear_out[4_700][channel];
            assert!(
                (ratio - expected).abs() < 1e-4,
                "channel {channel} ratio {ratio} vs {expected}"
            );
        }
        // Deactivating the voxel cell removes both its static collider and its
        // solid voxel; the next sync re-derives unity occlusion/air-only
        // low-pass without restarting or moving the voice.
        let cell = scene
            .components::<crate::VoxelCell>()
            .next()
            .map(|(node, _)| node)
            .unwrap();
        scene.set_active(cell, false).unwrap();
        let time = runtime.source_time(owner).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("voxel change must not restart the voice")
            })
            .unwrap();
        assert_eq!(runtime.source_occlusion(owner), Some(1.0));
        assert_eq!(runtime.source_time(owner), Some(time));
        assert_eq!(runtime.source_lowpass(owner), air_cutoff);
        let mut reopened = vec![[0.0; 2]; 2_400];
        runtime.render(&mut reopened);
        assert!(reopened[2_399][0] > voxel_out[4_700][0]);
        // Re-activating the cell restores voxel occlusion on the next sync.
        scene.set_active(cell, true).unwrap();
        let time = runtime.source_time(owner).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                panic!("voxel re-activation must not restart the voice")
            })
            .unwrap();
        assert!((runtime.source_occlusion(owner).unwrap() - expected).abs() < 1e-5);
        assert_eq!(runtime.source_time(owner), Some(time));
    }
    #[test]
    fn range_and_spatial_overrides_preserve_snapshot_occlusion() {
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let (mut runtime, owner) = walled_fixture(Vec3::X * 4.0, &[Vec3::X * 2.0], true, clip);
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        let muffle = runtime.source_lowpass(owner).unwrap();
        assert_eq!(muffle, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
        assert!(runtime.set_source_range(owner, 1.0, 5.0).unwrap());
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        assert_eq!(runtime.source_lowpass(owner), Some(muffle));
        let mut output = vec![[0.0; 2]; 128];
        runtime.render(&mut output);
        assert!((output[127][1] - 0.25 * 0.25 * 0.5).abs() < 1e-5);
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        assert_eq!(runtime.source_lowpass(owner), None);
        let mut output = [[0.0; 2]; 4];
        runtime.render(&mut output);
        assert_eq!(output, [[0.25, 0.25]; 4]);
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(muffle));
        let mut output = vec![[0.0; 2]; 128];
        runtime.render(&mut output);
        assert!((output[127][1] - 0.25 * 0.25 * 0.5).abs() < 1e-5);
    }
    #[test]
    fn snapshot_occlusion_recomputes_when_walls_change() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.1, 1.0, 1.0],
                },
            )
            .unwrap();
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let attenuation = (10.0 - 4.0) / (10.0 - 1.0);
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_occlusion(owner), Some(0.5));
        assert_eq!(
            runtime.source_lowpass(owner),
            Some(OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ)
        );
        let mut with_wall = vec![[0.0; 2]; 128];
        runtime.render(&mut with_wall);
        assert!((with_wall[127][1] - 0.25 * attenuation * 0.5).abs() < 1e-5);
        scene.remove_subtree(wall).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_occlusion(owner), Some(1.0));
        let air_cutoff = runtime.source_lowpass(owner).unwrap();
        assert!(
            (9_700.0..9_900.0).contains(&air_cutoff),
            "air cutoff {air_cutoff}"
        );
        let mut without_wall = vec![[0.0; 2]; 128];
        runtime.render(&mut without_wall);
        assert!((without_wall[127][1] - 0.25 * attenuation).abs() < 1e-5);
        assert!(without_wall[127][1] > with_wall[127][1] * 1.9);
    }
    #[test]
    fn invalid_snapshot_occlusion_gain_is_rejected() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let source = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                source,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 10.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.5] {
            let mut broken = snapshot.clone();
            broken.sources[0].occlusion_gain = invalid;
            assert!(runtime.synchronize(&broken, |_| Ok(clip.clone())).is_err());
        }
        assert_eq!(runtime.source_occlusion(source), Some(1.0));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers ranged playback, pause/resume, scene re-sync range changes, validation and atomicity"
    )]
    fn audio_range_plays_subrange_pauses_resyncs_and_validates() {
        let rate = 48_000_u32;
        let frames: Vec<[f32; 2]> = (0..10)
            .map(|i| {
                let value = (i + 1) as f32 * 0.05;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, frames.clone()).unwrap();
        let rate_seconds = 1.0 / rate as f32;
        let rate_seconds64 = f64::from(rate_seconds);
        let range = |start: f32, end: f32| AudioRange {
            start_seconds: start * rate_seconds,
            end_seconds: end * rate_seconds,
        };
        let source_descriptor = |looping: bool| AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping,
            spatial: false,
            near: 0.0,
            far: 1.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, source_descriptor(false))
            .unwrap();
        scene.insert_component(owner, range(2.0, 5.0)).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].range, Some(range(2.0, 5.0)));
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        let (start, end) = runtime.source_playback_range(owner).unwrap();
        assert!((start - 2.0 * rate_seconds).abs() < 1e-9);
        assert!((end - 5.0 * rate_seconds).abs() < 1e-9);
        assert!((runtime.source_time(owner).unwrap() - 2.0 * rate_seconds64).abs() < 1e-9);
        // Non-looping ranged source plays only frames 2..5 and then releases.
        let mut out = vec![[0.0; 2]; 6];
        runtime.render(&mut out);
        assert_eq!(out[0], frames[2]);
        assert_eq!(out[1], frames[3]);
        assert_eq!(out[2], frames[4]);
        assert!(out[3..].iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(runtime.source_time(owner), None);
        // Legacy source without AudioRange keeps full-clip playback.
        scene.remove_component::<AudioRange>(owner).unwrap();
        let legacy_snapshot = extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(legacy_snapshot.sources[0].range, None);
        let mut legacy = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        legacy
            .synchronize(&legacy_snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(legacy.source_time(owner), Some(0.0));
        let mut full_out = vec![[0.0; 2]; 10];
        legacy.render(&mut full_out);
        assert_eq!(full_out[0], frames[0]);
        assert_eq!(full_out[9], frames[9]);
        // Looping ranged source preserves range across pause/resume and live
        // scene re-sync applies changed range descriptors.
        let mut loop_scene = SceneGraph::new(2);
        let loop_owner = loop_scene.spawn(None, Transform::default()).unwrap();
        loop_scene
            .insert_component(loop_owner, source_descriptor(true))
            .unwrap();
        loop_scene
            .insert_component(loop_owner, range(1.0, 4.0))
            .unwrap();
        let mut loop_runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        loop_runtime
            .synchronize(&extract_scene_audio(&loop_scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let mut one = [[0.0; 2]; 1];
        loop_runtime.render(&mut one);
        assert_eq!(one[0], frames[1]);
        assert!(loop_runtime.set_source_paused(loop_owner, true).unwrap());
        let mut paused = [[1.0; 2]; 2];
        loop_runtime.render(&mut paused);
        assert_eq!(paused, [[0.0; 2]; 2]);
        assert!(
            (loop_runtime.source_time(loop_owner).unwrap() - 2.0 * rate_seconds64).abs() < 1e-9
        );
        assert!(loop_runtime.set_source_paused(loop_owner, false).unwrap());
        loop_runtime.render(&mut one);
        assert_eq!(one[0], frames[2]);
        assert!(
            (loop_runtime.source_time(loop_owner).unwrap() - 3.0 * rate_seconds64).abs() < 1e-9
        );
        // Range change relocates an out-of-range cursor to the new range start.
        loop_scene
            .insert_component(loop_owner, range(5.0, 8.0))
            .unwrap();
        loop_runtime
            .synchronize(&extract_scene_audio(&loop_scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert!(
            (loop_runtime.source_time(loop_owner).unwrap() - 5.0 * rate_seconds64).abs() < 1e-9
        );
        let mut changed = vec![[0.0; 2]; 3];
        loop_runtime.render(&mut changed);
        assert_eq!(&changed[..], &[frames[5], frames[6], frames[7]]);
        assert!(
            (loop_runtime.source_time(loop_owner).unwrap() - 5.0 * rate_seconds64).abs() < 1e-9
        );
        // Range change containing the cursor preserves the cursor without restart.
        loop_scene
            .insert_component(loop_owner, range(2.0, 9.0))
            .unwrap();
        loop_runtime
            .synchronize(&extract_scene_audio(&loop_scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert!(
            (loop_runtime.source_time(loop_owner).unwrap() - 5.0 * rate_seconds64).abs() < 1e-9
        );
        loop_runtime.render(&mut one);
        assert_eq!(one[0], frames[5]);
        // Invalid snapshot range descriptors/out-of-clip ranges fail preflight
        // without mutating the current voice/range.
        let snapshot = extract_scene_audio(&loop_scene, 1).unwrap();
        let time_before = loop_runtime.source_time(loop_owner);
        let range_before = loop_runtime.source_playback_range(loop_owner);
        for bad in [
            AudioRange {
                start_seconds: 0.0,
                end_seconds: 10.0,
            },
            AudioRange {
                start_seconds: f32::NAN,
                end_seconds: 0.5,
            },
            AudioRange {
                start_seconds: 0.7,
                end_seconds: 0.2,
            },
        ] {
            let mut broken = snapshot.clone();
            broken.sources[0].range = Some(bad);
            assert!(
                loop_runtime
                    .synchronize(&broken, |_| Ok(clip.clone()))
                    .is_err()
            );
        }
        assert_eq!(loop_runtime.source_time(loop_owner), time_before);
        assert_eq!(loop_runtime.source_playback_range(loop_owner), range_before);
    }

    #[test]
    fn audio_range_with_spatial_cone_and_doppler_keeps_playback_in_range() {
        let rate = 48_000_u32;
        let clip = Clip::new(rate, vec![[0.25, 0.25]; 8]).unwrap();
        let rate_seconds = 1.0 / rate as f32;
        let rate_seconds64 = f64::from(rate_seconds);
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(-2.0, 0.0, -2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 20.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioCone {
                    inner_cone_degrees: 30.0,
                    outer_cone_degrees: 120.0,
                    outer_gain: 0.25,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioRange {
                    start_seconds: 2.0 * rate_seconds,
                    end_seconds: 5.0 * rate_seconds,
                },
            )
            .unwrap();
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize_at(&extract_scene_audio(&scene, 1).unwrap(), 1.0 / 60.0, |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert!((runtime.source_time(owner).unwrap() - 2.0 * rate_seconds64).abs() < 1e-9);
        let mut out = vec![[0.0; 2]; 7];
        runtime.render(&mut out);
        assert!(out.iter().flatten().any(|sample| sample.abs() > 1e-6));
        let time = runtime.source_time(owner).unwrap();
        assert!(time >= 2.0 * rate_seconds64 && time < 5.0 * rate_seconds64);
        // Move the source to exercise Doppler + spatial/cone recompute; the
        // range stays active and the cursor keeps wrapping inside it.
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(-1.0, 0.0, -2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        runtime
            .synchronize_at(
                &extract_scene_audio(&scene, 1).unwrap(),
                1.0 / 120.0,
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert!(runtime.source_cone_gain(owner).is_some());
        assert!(runtime.source_pitch(owner).is_some());
        runtime.render(&mut out);
        let time = runtime.source_time(owner).unwrap();
        assert!(time >= 2.0 * rate_seconds64 && time < 5.0 * rate_seconds64);
        assert!(runtime.set_source_pitch(owner, 2.0).unwrap());
        runtime.render(&mut out);
        let time = runtime.source_time(owner).unwrap();
        assert!(time >= 2.0 * rate_seconds64 && time < 5.0 * rate_seconds64);
        // Seeking is absolute clip time and clamps into the active range.
        assert!(runtime.seek_source(owner, 0.0).unwrap());
        assert!((runtime.source_time(owner).unwrap() - 2.0 * rate_seconds64).abs() < 1e-9);
        assert!(runtime.seek_source(owner, 1.0).unwrap());
        let time = runtime.source_time(owner).unwrap();
        assert!(time >= 2.0 * rate_seconds64 && time < 5.0 * rate_seconds64);
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        runtime.render(&mut out);
        let time = runtime.source_time(owner).unwrap();
        assert!(time >= 2.0 * rate_seconds64 && time < 5.0 * rate_seconds64);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers spatial and non-spatial filter application, resync, validation and pause/resume"
    )]
    fn authored_filters_apply_to_spatial_and_non_spatial_and_resync_without_restart() {
        use crate::audio_scene::{AudioEchoFilter, AudioLowPassFilter};
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let spatial = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, -2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let flat = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, -4.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut spatial_source = doppler_source(true);
        spatial_source.gain = 1.0;
        let mut flat_source = doppler_source(false);
        flat_source.gain = 1.0;
        scene.insert_component(spatial, spatial_source).unwrap();
        scene.insert_component(flat, flat_source).unwrap();
        let low = AudioLowPassFilter {
            cutoff_hz: 800.0,
            resonance: 1.0,
            ..AudioLowPassFilter::default()
        };
        scene.insert_component(spatial, low.clone()).unwrap();
        scene.insert_component(flat, low.clone()).unwrap();
        let clip = spatial_sine_clip(300.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 2).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let expected = voxy_audio::AudioFilterSettings {
            low_pass: Some(low.settings()),
            ..voxy_audio::AudioFilterSettings::default()
        };
        assert_eq!(runtime.source_filters(spatial), Some(expected.clone()));
        assert_eq!(runtime.source_filters(flat), Some(expected));
        let mut before = vec![[0.0; 2]; 200];
        runtime.render(&mut before);
        assert!(before.iter().flatten().all(|value| value.is_finite()));
        assert!(before.iter().flatten().any(|value| *value != 0.0));
        let spatial_time = runtime.source_time(spatial).unwrap();
        let flat_time = runtime.source_time(flat).unwrap();
        assert!(spatial_time > 0.0 && flat_time > 0.0);

        // Scene resync parameter change: retune the spatial source's cutoff;
        // neither voice restarts and the non-spatial source keeps its filter.
        let retuned = AudioLowPassFilter {
            cutoff_hz: 1_500.0,
            resonance: 2.0,
            ..AudioLowPassFilter::default()
        };
        *scene
            .component_mut::<AudioLowPassFilter>(spatial)
            .unwrap()
            .unwrap() = retuned.clone();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_filters(spatial).unwrap().low_pass,
            Some(retuned.settings())
        );
        assert_eq!(
            runtime.source_filters(flat).unwrap().low_pass,
            Some(low.settings())
        );
        let mut after_resync = vec![[0.0; 2]; 30];
        runtime.render(&mut after_resync);
        assert!(runtime.source_time(spatial).unwrap() > spatial_time);
        assert!(runtime.source_time(flat).unwrap() > flat_time);
        // Re-synchronizing an identical snapshot is a no-op for the filter chain.
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_filters(spatial).unwrap().low_pass,
            Some(retuned.settings())
        );

        // Adding an echo component on the non-spatial owner applies in place.
        let echo = AudioEchoFilter {
            delay_ms: 20.0,
            decay_ratio: 0.4,
            wet_mix: 0.6,
            dry_mix: 0.9,
        };
        scene.insert_component(flat, echo).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_filters(flat).unwrap().echo,
            Some(echo.settings())
        );
        assert!(runtime.source_filters(flat).unwrap().low_pass.is_some());
        assert!(runtime.source_filters(spatial).unwrap().echo.is_none());

        // An invalid filter chain is rejected by snapshot preflight without
        // changing the live voice or its applied filters.
        let mut bad = snapshot.clone();
        bad.sources
            .iter_mut()
            .find(|source| source.owner == spatial)
            .unwrap()
            .filters
            .low_pass = Some(voxy_audio::LowPassFilterSettings {
            cutoff_hz: 0.0,
            resonance: 1.0,
            ..Default::default()
        });
        let time = runtime.source_time(spatial).unwrap();
        let error = runtime.synchronize(&bad, |_| Ok(clip.clone())).unwrap_err();
        assert!(error.to_string().contains("audio filters"), "{error}");
        assert_eq!(runtime.source_time(spatial), Some(time));
        assert_eq!(
            runtime.source_filters(spatial).unwrap().low_pass,
            Some(retuned.settings())
        );

        // Pause freezes filter state and the cursor; resume continues.
        runtime.set_source_paused(flat, true).unwrap();
        let paused_time = runtime.source_time(flat).unwrap();
        let mut while_paused = vec![[0.0; 2]; 100];
        runtime.render(&mut while_paused);
        assert!(while_paused.iter().flatten().all(|value| value.is_finite()));
        assert_eq!(runtime.source_time(flat), Some(paused_time));
        runtime.set_source_paused(flat, false).unwrap();
        let mut resumed = vec![[0.0; 2]; 100];
        runtime.render(&mut resumed);
        assert!(resumed.iter().flatten().all(|value| value.is_finite()));
        assert!(runtime.source_time(flat).unwrap() > paused_time);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers per-voice reverb sync, resync/no-restart, bypass, pause, validation and bounded drain"
    )]
    fn authored_reverb_filter_applies_resyncs_validates_and_drains_bounded_tail() {
        use crate::audio_scene::AudioReverbFilter;
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let spatial = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, -2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let flat = scene.spawn(None, Transform::default()).unwrap();
        let mut spatial_source = doppler_source(true);
        spatial_source.gain = 1.0;
        let mut flat_source = doppler_source(false);
        flat_source.gain = 1.0;
        scene.insert_component(spatial, spatial_source).unwrap();
        scene.insert_component(flat, flat_source).unwrap();
        let reverb = AudioReverbFilter {
            preset: None,
            dry_level: 0.9,
            room: 0.55,
            room_hf: 0.2,
            decay_time: 0.4,
            decay_hf_ratio: 0.8,
            reflections_level: 0.3,
            reflections_delay: 0.01,
            reverb_level: 0.4,
            reverb_delay: 0.02,
            diffusion: 0.8,
            density: 80.0,
            hf_reference: 4_000.0,
            lf_reference: 250.0,
        };
        scene.insert_component(spatial, reverb).unwrap();
        scene.insert_component(flat, reverb).unwrap();
        let clip = spatial_sine_clip(300.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 2).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(
            runtime.source_reverb_filter(spatial),
            Some(reverb.settings())
        );
        assert_eq!(runtime.source_reverb_filter(flat), Some(reverb.settings()));
        assert_eq!(
            runtime.source_filters(spatial).unwrap().reverb_filter,
            Some(reverb.settings())
        );
        let mut before = vec![[0.0; 2]; 240];
        runtime.render(&mut before);
        assert!(before.iter().flatten().all(|value| value.is_finite()));
        let spatial_time = runtime.source_time(spatial).unwrap();
        let flat_time = runtime.source_time(flat).unwrap();
        assert!(spatial_time > 0.0 && flat_time > 0.0);

        // Scalar reverb retune applies in place without restarting/advancing.
        scene
            .component_mut::<AudioReverbFilter>(spatial)
            .unwrap()
            .unwrap()
            .decay_time = 0.8;
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_reverb_filter(spatial).unwrap().decay_time,
            0.8
        );
        assert_eq!(runtime.source_time(spatial), Some(spatial_time));
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_time(spatial), Some(spatial_time));

        // A room change rebuilds only the reverb delay lines, still no restart.
        scene
            .component_mut::<AudioReverbFilter>(spatial)
            .unwrap()
            .unwrap()
            .room = 0.8;
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_reverb_filter(spatial).unwrap().room, 0.8);
        assert_eq!(runtime.source_time(spatial), Some(spatial_time));

        // `AudioSource::bypass` clears the applied chain (reverb included).
        scene
            .component_mut::<AudioSource>(spatial)
            .unwrap()
            .unwrap()
            .bypass = true;
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_reverb_filter(spatial), None);
        assert!(runtime.source_filters(spatial).unwrap().is_bypass());
        assert!(runtime.source_reverb_filter(flat).is_some());
        scene
            .component_mut::<AudioSource>(spatial)
            .unwrap()
            .unwrap()
            .bypass = false;

        // An invalid reverb filter is rejected by snapshot preflight without
        // changing the live voice or its applied filter.
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        let applied = runtime.source_reverb_filter(spatial).unwrap();
        let mut bad = snapshot.clone();
        bad.sources
            .iter_mut()
            .find(|source| source.owner == spatial)
            .unwrap()
            .filters
            .reverb_filter = Some(voxy_audio::AudioReverbFilterSettings {
            decay_time: 0.0,
            ..applied
        });
        let error = runtime.synchronize(&bad, |_| Ok(clip.clone())).unwrap_err();
        assert!(error.to_string().contains("audio filters"), "{error}");
        assert_eq!(runtime.source_reverb_filter(spatial), Some(applied));
        assert_eq!(runtime.source_time(spatial), Some(spatial_time));

        // Pause freezes the cursor; resume continues the same voice and filter.
        runtime.set_source_paused(flat, true).unwrap();
        let paused_time = runtime.source_time(flat).unwrap();
        runtime.render(&mut vec![[0.0; 2]; 100]);
        assert_eq!(runtime.source_time(flat), Some(paused_time));
        runtime.set_source_paused(flat, false).unwrap();
        runtime.render(&mut vec![[0.0; 2]; 100]);
        assert!(runtime.source_time(flat).unwrap() > paused_time);

        // A non-looping one-shot drains the bounded reverb tail and releases.
        let mut tail_scene = SceneGraph::new(1);
        let owner = tail_scene.spawn(None, Transform::default()).unwrap();
        let mut tail_source = doppler_source(false);
        tail_source.looping = false;
        tail_scene.insert_component(owner, tail_source).unwrap();
        let tail_filter = AudioReverbFilter {
            dry_level: 0.0,
            reflections_level: 0.0,
            reverb_level: 0.5,
            decay_time: 0.3,
            decay_hf_ratio: 1.0,
            ..AudioReverbFilter::default()
        };
        tail_scene.insert_component(owner, tail_filter).unwrap();
        let short = spatial_sine_clip(300.0, 480);
        let mut tail_runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        tail_runtime
            .synchronize(&extract_scene_audio(&tail_scene, 1).unwrap(), |_| {
                Ok(short.clone())
            })
            .unwrap();
        assert_eq!(
            tail_runtime.source_reverb_filter(owner),
            Some(tail_filter.settings())
        );
        let mut clip_out = vec![[0.0; 2]; 480];
        tail_runtime.render(&mut clip_out);
        let tail = tail_filter.settings().tail_frames(48_000);
        assert!(tail > 480);
        let mut drain = vec![[0.0; 2]; tail + 64];
        tail_runtime.render(&mut drain);
        assert!(drain.iter().flatten().all(|value| value.is_finite()));
        assert!(
            drain[..tail / 2]
                .iter()
                .flatten()
                .any(|value| *value != 0.0)
        );
        assert_eq!(tail_runtime.source_reverb_filter(owner), None);
    }

    #[test]
    fn audio_reverb_filter_preset_applies_effective_settings_and_switches_preset() {
        use crate::audio_scene::{AudioReverbFilter, AudioReverbPreset};
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut source = doppler_source(false);
        source.gain = 1.0;
        scene.insert_component(owner, source).unwrap();
        let cave = AudioReverbFilter::from_preset(AudioReverbPreset::Cave);
        let cave_settings = cave.settings();
        // Misleading raw fields: the preset row wins for extraction/runtime.
        let authored = AudioReverbFilter {
            dry_level: 5.0,
            decay_time: 0.0,
            reverb_level: 0.0,
            ..cave
        };
        scene.insert_component(owner, authored).unwrap();
        let clip = spatial_sine_clip(300.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(cave_settings)
        );
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_reverb_filter(owner), Some(cave_settings));
        assert_eq!(
            runtime.source_filters(owner).unwrap().reverb_filter,
            Some(cave_settings)
        );
        let mut out = vec![[0.0; 2]; 240];
        runtime.render(&mut out);
        assert!(out.iter().flatten().all(|value| value.is_finite()));
        let first_time = runtime.source_time(owner).unwrap();
        assert!(first_time > 0.0);

        // Switching presets retunes the same voice in place (no restart); the
        // old raw fields stay authored but are ignored while the preset is on.
        let hallway = AudioReverbFilter::from_preset(AudioReverbPreset::Hallway);
        scene
            .component_mut::<AudioReverbFilter>(owner)
            .unwrap()
            .unwrap()
            .preset = Some(AudioReverbPreset::Hallway);
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(hallway.settings())
        );
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_reverb_filter(owner),
            Some(hallway.settings())
        );
        assert_eq!(runtime.source_time(owner), Some(first_time));
        let mut out = vec![[0.0; 2]; 120];
        runtime.render(&mut out);
        assert!(out.iter().flatten().all(|value| value.is_finite()));

        // Clearing the preset and authoring the resolved raw descriptor
        // extracts the same effective settings as the preset did.
        let resolved = hallway.effective();
        assert_eq!(resolved.preset, None);
        scene.insert_component(owner, resolved).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(
            snapshot.sources[0].filters.reverb_filter,
            Some(hallway.settings())
        );
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_reverb_filter(owner),
            Some(hallway.settings())
        );

        // Preset `default` is the legacy dry bypass: the applied reverb filter
        // is removed without restarting the voice.
        scene
            .insert_component(
                owner,
                AudioReverbFilter::from_preset(AudioReverbPreset::Default),
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert!(snapshot.sources[0].filters.reverb_filter.is_none());
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_reverb_filter(owner), None);
        assert!(runtime.source_filters(owner).unwrap().is_bypass());
        let mut out = vec![[0.0; 2]; 120];
        runtime.render(&mut out);
        assert!(out.iter().flatten().all(|value| value.is_finite()));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers authored pitch, mute, local overrides, timeline continuity and Doppler composition"
    )]
    fn authored_pitch_and_mute_keep_timeline_and_compose_with_user_pitch_and_doppler() {
        let clip = Clip::new(48_000, vec![[0.25; 2]; 48_000]).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            pitch: 2.0,
            ..Default::default()
        };
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_base_pitch(owner), Some(2.0));
        assert_eq!(runtime.source_pitch(owner), Some(2.0));
        runtime.render(&mut vec![[0.0; 2]; 480]);
        let t0 = runtime.source_time(owner).unwrap();
        assert!(
            (t0 - 0.02).abs() < 1e-5,
            "authored pitch 2.0 advanced to {t0}"
        );

        // Editing the authored pitch retunes the live voice without restart.
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .pitch = 1.5;
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_base_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_pitch(owner), Some(1.5));
        assert_eq!(runtime.source_time(owner), Some(t0));
        runtime.render(&mut vec![[0.0; 2]; 480]);
        let t1 = runtime.source_time(owner).unwrap();
        assert!((t1 - t0 - 480.0 * 1.5 / 48_000.0).abs() < 1e-5);

        // A local set_source_pitch override survives an unchanged authored pitch.
        assert!(runtime.set_source_pitch(owner, 1.25).unwrap());
        assert_eq!(runtime.source_base_pitch(owner), Some(1.25));
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_base_pitch(owner), Some(1.25));
        assert_eq!(runtime.source_pitch(owner), Some(1.25));
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .pitch = 0.5;
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_base_pitch(owner), Some(0.5));
        assert_eq!(runtime.source_pitch(owner), Some(0.5));

        // Mute is a gain of zero, not a pause/restart: the cursor advances.
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .mute = true;
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_muted(owner), Some(true));
        assert_eq!(runtime.source_gain(owner), Some(0.8));
        let before_mute = runtime.source_time(owner).unwrap();
        let mut muted = vec![[1.0; 2]; 480];
        runtime.render(&mut muted);
        assert!(muted.iter().all(|frame| *frame == [0.0; 2]));
        let after_mute = runtime.source_time(owner).unwrap();
        assert!(after_mute > before_mute);
        assert!(runtime.set_source_mute(owner, false).unwrap());
        let mut audible = vec![[0.0; 2]; 32];
        runtime.render(&mut audible);
        assert!(
            audible
                .iter()
                .all(|frame| (frame[0] - 0.2).abs() < 1e-5 && frame[0] == frame[1])
        );
        assert!(runtime.set_source_mute(owner, true).unwrap());
        assert!(runtime.ramp_source_gain(owner, 0.4, 0).unwrap());
        assert_eq!(runtime.source_gain(owner), Some(0.4));
        let mut muted = vec![[1.0; 2]; 16];
        runtime.render(&mut muted);
        assert!(muted.iter().all(|frame| *frame == [0.0; 2]));
        assert!(runtime.set_source_mute(owner, false).unwrap());
        let mut audible = vec![[0.0; 2]; 8];
        runtime.render(&mut audible);
        assert!((audible[7][0] - 0.1).abs() < 1e-5, "{:?}", audible[7]);

        // Authored pitch composes with Doppler through the pre-existing clamp.
        let doppler_clip = doppler_clip();
        let (mut dscene, downer, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        *dscene
            .component_mut::<AudioSource>(downer)
            .unwrap()
            .unwrap() = AudioSource {
            pitch: 2.0,
            ..doppler_source(true)
        };
        let mut druntime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut druntime, &dscene, 0.1, &doppler_clip);
        move_audio_node(&mut dscene, downer, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut druntime, &dscene, 0.1, &doppler_clip);
        let doppler = druntime.source_doppler_pitch(downer).unwrap();
        assert_eq!(druntime.source_base_pitch(downer), Some(2.0));
        assert_eq!(
            druntime.source_pitch(downer),
            Some((2.0 * doppler).clamp(0.25, 4.0))
        );
    }

    #[test]
    fn authored_rolloff_modes_apply_legacy_linear_and_logarithmic_curves() {
        let clip = Clip::new(48_000, vec![[0.25; 2]]).unwrap();
        let build = |mode: AudioRolloffMode, distance: f32| {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(distance, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        rolloff_mode: mode,
                        ..Default::default()
                    },
                )
                .unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            (runtime, owner, scene)
        };
        let steady = |runtime: &mut SceneAudioRuntime| {
            let mut output = vec![[0.0; 2]; 4096];
            runtime.render(&mut output);
            output[4095]
        };
        let (mut legacy, legacy_owner, _) = build(AudioRolloffMode::Legacy, 16.0);
        let (mut linear, linear_owner, _) = build(AudioRolloffMode::Linear, 16.0);
        assert_eq!(
            legacy.source_rolloff_mode(legacy_owner),
            Some(AudioRolloffMode::Legacy)
        );
        assert_eq!(
            linear.source_rolloff_mode(linear_owner),
            Some(AudioRolloffMode::Linear)
        );
        let legacy_frame = steady(&mut legacy);
        let linear_frame = steady(&mut linear);
        assert_eq!(
            legacy_frame.map(f32::to_bits),
            linear_frame.map(f32::to_bits)
        );

        let (mut logarithmic, log_owner, _) = build(AudioRolloffMode::Logarithmic, 16.0);
        assert_eq!(
            logarithmic.source_rolloff_mode(log_owner),
            Some(AudioRolloffMode::Logarithmic)
        );
        let log_frame = steady(&mut logarithmic);
        assert!(log_frame[0].abs() < 1e-6);
        assert!((log_frame[1] - 0.125).abs() < 1e-5, "{log_frame:?}");
        assert!(
            (linear_frame[1] - 0.25 / 3.0).abs() < 1e-5,
            "{linear_frame:?}"
        );

        // Logarithmic keeps falling as near/d beyond far without reaching zero;
        // Linear is silent beyond far.
        let (mut log_far, _, _) = build(AudioRolloffMode::Logarithmic, 25.0);
        let log_far_frame = steady(&mut log_far);
        assert!((log_far_frame[1] - 0.08).abs() < 1e-5, "{log_far_frame:?}");
        let (mut linear_far, _, _) = build(AudioRolloffMode::Linear, 25.0);
        assert_eq!(steady(&mut linear_far), [0.0; 2]);

        // A local range update reapplies the authored rolloff curve.
        assert!(logarithmic.set_source_range(log_owner, 8.0, 12.0).unwrap());
        let retuned = steady(&mut logarithmic);
        assert!((retuned[1] - 0.125).abs() < 1e-5, "{retuned:?}");
        let (mut linear_ranged, ranged_owner, _) = build(AudioRolloffMode::Linear, 16.0);
        assert!(
            linear_ranged
                .set_source_range(ranged_owner, 8.0, 10.0)
                .unwrap()
        );
        assert_eq!(steady(&mut linear_ranged), [0.0; 2]);
    }

    #[test]
    fn authored_bypass_disables_only_the_filter_chain_and_restores_it() {
        use crate::audio_scene::AudioLowPassFilter;
        let clip = spatial_sine_clip(3_000.0, 9_600);
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            bypass: true,
            ..Default::default()
        };
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let low = AudioLowPassFilter {
            cutoff_hz: 500.0,
            resonance: 1.0,
            ..AudioLowPassFilter::default()
        };
        scene.insert_component(owner, low.clone()).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_bypass(owner), Some(true));
        assert_eq!(
            runtime.source_filters(owner),
            Some(voxy_audio::AudioFilterSettings::default())
        );
        let mut bypassed = vec![[0.0; 2]; 400];
        runtime.render(&mut bypassed);
        let time = runtime.source_time(owner).unwrap();
        assert!(time > 0.0);
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .bypass = false;
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_bypass(owner), Some(false));
        assert_eq!(
            runtime.source_filters(owner),
            Some(voxy_audio::AudioFilterSettings {
                low_pass: Some(low.settings()),
                ..voxy_audio::AudioFilterSettings::default()
            })
        );
        assert_eq!(runtime.source_time(owner), Some(time));
        let mut filtered = vec![[0.0; 2]; 400];
        runtime.render(&mut filtered);
        assert!(runtime.source_time(owner).unwrap() > time);
        let rms = |frames: &[[f32; 2]]| -> f64 {
            (frames
                .iter()
                .map(|frame| f64::from(frame[0]).powi(2))
                .sum::<f64>()
                / frames.len() as f64)
                .sqrt()
        };
        assert!(rms(&filtered) < rms(&bypassed) * 0.25);
        // Priority is stored, validated metadata (lower number = higher).
        let mut priority = descriptor;
        priority.priority = 7;
        priority.bypass = false;
        scene.insert_component(owner, priority).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_priority(owner), Some(7));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers listener volume scaling, pause freezing, legacy bit-identity, validation and authored sync"
    )]
    fn listener_volume_and_pause_scale_and_freeze_final_output_while_legacy_is_identical() {
        let clip = spatial_sine_clip(440.0, 9_600);
        let build = || {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: false,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            (runtime, owner, listener, scene)
        };
        let (mut control, control_owner, _, _) = build();
        let (mut runtime, owner, listener, mut scene) = build();
        let (mut a, mut b) = (vec![[0.0; 2]; 256], vec![[0.0; 2]; 256]);
        control.render(&mut a);
        runtime.render(&mut b);
        assert_eq!(sample_bits(&a), sample_bits(&b));
        assert_eq!(runtime.listener_volume(), Some(1.0));
        assert_eq!(runtime.listener_paused(), Some(false));
        assert_eq!(runtime.listener_pause(), Some(false));

        assert!(runtime.set_listener_volume(0.5).unwrap());
        assert_eq!(runtime.listener_volume(), Some(0.5));
        let (mut a, mut b) = (vec![[0.0; 2]; 320], vec![[0.0; 2]; 320]);
        control.render(&mut a);
        runtime.render(&mut b);
        for (scaled, plain) in b.iter().zip(&a) {
            assert!((scaled[0] - plain[0] * 0.5).abs() < 1e-6);
            assert!((scaled[1] - plain[1] * 0.5).abs() < 1e-6);
        }
        assert_eq!(
            runtime.source_time(owner),
            control.source_time(control_owner)
        );
        for invalid in [f32::NAN, f32::INFINITY, -0.001, 1.001] {
            assert!(runtime.set_listener_volume(invalid).is_err());
        }
        assert_eq!(runtime.listener_volume(), Some(0.5));
        // Volume 1.0 returns to the exact unbounded legacy bits.
        assert!(runtime.set_listener_volume(1.0).unwrap());
        let (mut a, mut b) = (vec![[0.0; 2]; 257], vec![[0.0; 2]; 257]);
        control.render(&mut a);
        runtime.render(&mut b);
        assert_eq!(sample_bits(&a), sample_bits(&b));

        // Listener pause emits silence, freezes cursors and resumes bit-exactly.
        assert!(runtime.set_listener_paused(true).unwrap());
        assert_eq!(runtime.listener_paused(), Some(true));
        let paused_time = runtime.source_time(owner).unwrap();
        let control_time = control.source_time(control_owner).unwrap();
        assert_eq!(paused_time, control_time);
        let mut paused = vec![[1.0; 2]; 512];
        runtime.render(&mut paused);
        assert!(paused.iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(runtime.source_time(owner), Some(paused_time));
        assert_eq!(
            runtime.source_time(owner),
            control.source_time(control_owner)
        );
        assert!(runtime.set_listener_pause(false).unwrap());
        let (mut a, mut b) = (vec![[0.0; 2]; 480], vec![[0.0; 2]; 480]);
        control.render(&mut a);
        runtime.render(&mut b);
        assert_eq!(sample_bits(&a), sample_bits(&b));

        // Authored listener fields arrive through sync; invalid volumes reject
        // the whole snapshot before changing state.
        scene
            .component_mut::<AudioListener>(listener)
            .unwrap()
            .unwrap()
            .volume = 0.25;
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.listener_volume(), Some(0.25));
        let mut small = vec![[0.0; 2]; 64];
        runtime.render(&mut small);
        assert!(
            small
                .iter()
                .flatten()
                .all(|sample| sample.abs() <= 0.125 + 1e-6)
        );
        let (mut bad, _, _, _) = build();
        let mut bad_snapshot = extract_scene_audio(&scene, 1).unwrap();
        bad_snapshot.listener.as_mut().unwrap().volume = 1.5;
        assert!(
            bad.synchronize(&bad_snapshot, |_| Ok(clip.clone()))
                .is_err()
        );
        assert_eq!(bad.listener_volume(), Some(1.0));
        let mut no_listener = SceneGraph::new(1);
        let _owner = no_listener.spawn(None, Transform::default()).unwrap();
        let mut silent = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        silent
            .synchronize(&extract_scene_audio(&no_listener, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(silent.listener_volume(), None);
        assert_eq!(silent.listener_paused(), None);
        assert!(!silent.set_listener_volume(0.5).unwrap());
        assert!(!silent.set_listener_paused(true).unwrap());
        let mut out = vec![[0.0; 2]; 8];
        silent.render(&mut out);
        assert!(out.iter().all(|frame| *frame == [0.0; 2]));
    }

    fn scalar_fixture(
        position: Vec3,
        configure: impl FnOnce(&mut AudioSource),
        clip: Clip,
    ) -> (SceneGraph, SceneAudioRuntime, NodeId) {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: position,
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        configure(&mut descriptor);
        scene.insert_component(owner, descriptor).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        (scene, runtime, owner)
    }

    #[test]
    fn pan_stereo_balances_channels_and_composes_with_gain_mute_and_spatial() {
        let clip = Clip::new(48_000, vec![[0.5, 0.5]; 4]).unwrap();
        for (pan, expected) in [
            (0.0_f32, [0.5_f32, 0.5]),
            (-1.0, [0.5, 0.0]),
            (1.0, [0.0, 0.5]),
            (-0.25, [0.5, 0.375]),
            (0.5, [0.25, 0.5]),
        ] {
            let (_, mut runtime, _) = scalar_fixture(
                Vec3::ZERO,
                |descriptor| {
                    descriptor.spatial = false;
                    descriptor.pan_stereo = pan;
                },
                clip.clone(),
            );
            let mut out = [[0.0; 2]; 4];
            runtime.render(&mut out);
            for frame in out {
                assert!(
                    (frame[0] - expected[0]).abs() < 1e-6,
                    "pan {pan}: {frame:?}"
                );
                assert!(
                    (frame[1] - expected[1]).abs() < 1e-6,
                    "pan {pan}: {frame:?}"
                );
            }
        }
        // Pan composes with authored gain; mute still forces silence.
        let (_, mut gained, _) = scalar_fixture(
            Vec3::ZERO,
            |descriptor| {
                descriptor.spatial = false;
                descriptor.pan_stereo = 0.5;
                descriptor.gain = 0.5;
            },
            clip.clone(),
        );
        let mut out = [[0.0; 2]; 4];
        gained.render(&mut out);
        assert!((out[0][0] - 0.125).abs() < 1e-6);
        assert!((out[0][1] - 0.25).abs() < 1e-6);
        let (_, mut muted, _) = scalar_fixture(
            Vec3::ZERO,
            |descriptor| {
                descriptor.spatial = false;
                descriptor.pan_stereo = 0.5;
                descriptor.mute = true;
            },
            clip.clone(),
        );
        let mut out = [[0.0; 2]; 4];
        muted.render(&mut out);
        assert!(out.iter().all(|frame| *frame == [0.0; 2]));
        // Pan is applied after the 3D route: negative pan attenuates the right
        // ear and positive pan the left ear, leaving the other ear untouched.
        let position = Vec3::new(5.0, 0.0, -5.0);
        let gains =
            voxy_audio::spatial_gains([0.0; 3], [1.0, 0.0, 0.0], position.to_array(), 8.0, 20.0)
                .unwrap();
        assert!(gains[1] > gains[0]);
        let clip = Clip::new(48_000, vec![[0.5, 0.5]; 48_000]).unwrap();
        for (pan, balance) in [(-0.5_f32, [1.0_f32, 0.5]), (0.5, [0.5, 1.0])] {
            let (_, mut runtime, _) = scalar_fixture(
                position,
                |descriptor| {
                    descriptor.near = 8.0;
                    descriptor.pan_stereo = pan;
                },
                clip.clone(),
            );
            let mut out = vec![[0.0; 2]; 1024];
            runtime.render(&mut out);
            let steady = out[1023];
            assert!(
                (steady[0] - 0.5 * gains[0] * balance[0]).abs() < 1e-4,
                "pan {pan}: {steady:?}"
            );
            assert!(
                (steady[1] - 0.5 * gains[1] * balance[1]).abs() < 1e-4,
                "pan {pan}: {steady:?}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers 2D/3D blend gains, low-pass, ITD, head shadow, pinna, gate bit-identity and no-listener pause gating"
    )]
    fn spatial_blend_interpolates_the_spatial_route_and_keeps_gate_endpoints_bit_identical() {
        let position = [5.0, 0.0, 5.0];
        let clip = Clip::new(48_000, vec![[0.5, 0.5]; 48_000]).unwrap();
        let gains_3d =
            voxy_audio::spatial_gains([0.0; 3], [1.0, 0.0, 0.0], position, 1.0, 20.0).unwrap();
        let raw_itd = crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], position, 20.0);
        let raw_shadow = crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], position);
        let raw_cue = crate::source_pinna_cue(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
            position,
        )
        .unwrap();
        assert!(raw_itd > 0.0);
        assert!(raw_shadow > 0.0);
        assert!(raw_cue.notch_depth > 0.0);

        let (_, full, full_owner) =
            scalar_fixture(Vec3::from_array(position), |_| {}, clip.clone());
        let full_itd = full.source_itd(full_owner).unwrap();
        let full_shadow = full.source_head_shadow(full_owner).unwrap();
        let full_cutoff = full
            .source_lowpass(full_owner)
            .expect("air-absorption cutoff outside near");
        let full_cue = full.source_pinna_cue(full_owner).unwrap();
        assert_eq!(full_itd.to_bits(), raw_itd.to_bits());
        assert_eq!(full_shadow.to_bits(), raw_shadow.to_bits());
        assert_eq!(full_cue, raw_cue);

        let weight = 0.5_f32;
        let (_, mut blended, owner) = scalar_fixture(
            Vec3::from_array(position),
            |descriptor| descriptor.spatial_blend = Some(weight),
            clip.clone(),
        );
        let ceiling = 48_000.0 * SPATIAL_LOWPASS_NYQUIST_RATIO;
        let expected_gains = [
            1.0 - weight + weight * gains_3d[0],
            1.0 - weight + weight * gains_3d[1],
        ];
        assert_eq!(
            blended.source_itd(owner).unwrap().to_bits(),
            (full_itd * weight).to_bits()
        );
        assert_eq!(
            blended.source_head_shadow(owner).unwrap().to_bits(),
            (full_shadow * weight).to_bits()
        );
        let cutoff = blended.source_lowpass(owner).unwrap();
        assert_eq!(
            cutoff.to_bits(),
            blend_lowpass_cutoff(Some(full_cutoff), weight, ceiling)
                .unwrap()
                .to_bits()
        );
        assert!(cutoff > full_cutoff && cutoff < ceiling);
        assert_eq!(
            blended.source_pinna_cue(owner),
            Some(blend_pinna_cue(raw_cue, weight))
        );
        let pinna = blended.source_pinna_cue(owner).unwrap();
        assert!(pinna.cutoff_hz > raw_cue.cutoff_hz);
        assert!(pinna.notch_depth < raw_cue.notch_depth);
        assert_eq!(blended.source_spatial_weight(owner), Some(weight));
        assert_eq!(blended.source_spatial_blend(owner), Some(Some(weight)));
        // Steady-state output equals the blended per-ear gain times the 0.5 clip.
        let mut out = vec![[0.0; 2]; 4096];
        blended.render(&mut out);
        let steady = out[4095];
        assert!(
            (steady[0] - 0.5 * expected_gains[0]).abs() < 1e-4,
            "{steady:?}"
        );
        assert!(
            (steady[1] - 0.5 * expected_gains[1]).abs() < 1e-4,
            "{steady:?}"
        );
        assert!(steady[0] > 0.5 * gains_3d[0] && steady[0] < 0.5);
        assert!(steady[1] > 0.5 * gains_3d[1] && steady[1] < 0.5);

        // `Some(1.0)` == legacy 3D, `Some(0.0)` == legacy 2D, and a non-spatial
        // source ignores `spatial_blend`.
        let sine = spatial_sine_clip(440.0, 4096);
        let run = |configure: &dyn Fn(&mut AudioSource)| -> Vec<u32> {
            let (_, mut runtime, _) = scalar_fixture(
                Vec3::from_array(position),
                |descriptor| configure(descriptor),
                sine.clone(),
            );
            let mut out = vec![[0.0; 2]; 1024];
            runtime.render(&mut out);
            sample_bits(&out)
        };
        let legacy_3d = run(&|_: &mut AudioSource| {});
        assert_eq!(legacy_3d, run(&|d| d.spatial_blend = Some(1.0)));
        let legacy_2d = run(&|d| d.spatial = false);
        assert_eq!(legacy_2d, run(&|d| d.spatial_blend = Some(0.0)));
        assert_eq!(
            legacy_2d,
            run(&|d| {
                d.spatial = false;
                d.spatial_blend = Some(0.5);
            })
        );
        let half = run(&|d| d.spatial_blend = Some(0.5));
        assert_ne!(half, legacy_3d);
        assert_ne!(half, legacy_2d);

        // A `Some(0.0)` spatial source with no listener is a 2D source and is
        // not paused; a fractional blend still requires a listener.
        for (blend, audible) in [(0.0_f32, true), (0.5, false)] {
            let mut scene = SceneGraph::new(1);
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::from_array(position),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        spatial_blend: Some(blend),
                        ..Default::default()
                    },
                )
                .unwrap();
            let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(sine.clone())
                })
                .unwrap();
            let mut out = vec![[0.0; 2]; 64];
            runtime.render(&mut out);
            assert_eq!(
                out.iter().flatten().any(|sample| *sample != 0.0),
                audible,
                "blend {blend}"
            );
        }
    }

    #[test]
    fn spatial_scalar_changes_resynchronize_without_restart() {
        let clip = spatial_sine_clip(440.0, 48_000);
        let position = [5.0, 0.0, 5.0];
        let (mut scene, mut runtime, owner) = scalar_fixture(
            Vec3::from_array(position),
            |descriptor| descriptor.spatial_blend = Some(1.0),
            clip.clone(),
        );
        let voice = runtime.source_voice_id(owner).unwrap();
        runtime.render(&mut [[0.0; 2]; 64]);
        let time = runtime.source_time(owner).unwrap();
        assert!(time > 0.0);
        let raw_itd = crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], position, 20.0);
        assert_eq!(
            runtime.source_itd(owner).unwrap().to_bits(),
            raw_itd.to_bits()
        );
        {
            let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
            descriptor.spatial_blend = Some(0.5);
            descriptor.pan_stereo = -0.5;
        }
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time));
        assert_eq!(runtime.voice_evictions(), 0);
        assert_eq!(runtime.source_spatial_blend(owner), Some(Some(0.5)));
        assert_eq!(runtime.source_pan_stereo(owner), Some(-0.5));
        assert_eq!(
            runtime.source_itd(owner).unwrap().to_bits(),
            (raw_itd * 0.5).to_bits()
        );
        assert!(runtime.source_lowpass(owner).is_some());
        runtime.render(&mut [[0.0; 2]; 64]);
        let advanced = runtime.source_time(owner).unwrap();
        assert!(advanced > time);
        // A later sync changing only pan keeps the same voice and cursor.
        {
            let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
            descriptor.pan_stereo = 1.0;
        }
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(advanced));
        assert_eq!(runtime.source_pan_stereo(owner), Some(1.0));
    }

    fn scalar_render(
        position: Vec3,
        configure: impl FnOnce(&mut AudioSource),
        clip: &Clip,
        frames: usize,
    ) -> (Vec<[f32; 2]>, SceneAudioRuntime, NodeId) {
        let (_, mut runtime, owner) = scalar_fixture(position, configure, clip.clone());
        let mut out = vec![[0.0; 2]; frames];
        runtime.render(&mut out);
        (out, runtime, owner)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers spread gain widening, power, diffuse endpoint, and spatial_blend/pan/cone/occlusion composition"
    )]
    fn spread_widens_stereo_image_and_composes_with_spatial_blend_pan_and_cone() {
        let position = Vec3::new(5.0, 0.0, -5.0);
        let clip = Clip::new(48_000, vec![[0.5, 0.5]; 48_000]).unwrap();
        let base_gains =
            voxy_audio::spatial_gains([0.0; 3], [1.0, 0.0, 0.0], position.to_array(), 8.0, 20.0)
                .unwrap();
        assert!(base_gains[0] < base_gains[1]);

        // Default (serde/descriptor default) spread is 0 and stays bit-identical
        // to the explicit legacy point-source route.
        let (default_out, _, _) =
            scalar_render(position, |descriptor| descriptor.near = 8.0, &clip, 1024);
        let (zero_out, zero_runtime, zero_owner) = scalar_render(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spread = 0.0;
            },
            &clip,
            1024,
        );
        assert_eq!(sample_bits(&default_out), sample_bits(&zero_out));
        for channel in 0..2 {
            let expected = 0.5 * base_gains[channel];
            assert!(
                (zero_out[1023][channel] - expected).abs() < 1e-4,
                "spread 0 channel {channel}: {:?} expected {expected}",
                zero_out[1023]
            );
        }
        let reference_itd = zero_runtime.source_itd(zero_owner);
        let reference_shadow = zero_runtime.source_head_shadow(zero_owner);
        let reference_cue = zero_runtime.source_pinna_cue(zero_owner);
        let reference_lowpass = zero_runtime.source_lowpass(zero_owner);

        let spreads = [0.0_f32, 90.0, 180.0, 270.0, 360.0];
        let mut widths = Vec::new();
        let mut powers = Vec::new();
        for spread in spreads {
            let (out, runtime, owner) = scalar_render(
                position,
                |descriptor| {
                    descriptor.near = 8.0;
                    descriptor.spread = spread;
                },
                &clip,
                1024,
            );
            let steady = out[1023];
            let expected = spread_spatial_gains(base_gains, spread);
            for channel in 0..2 {
                assert!(
                    (steady[channel] - 0.5 * expected[channel]).abs() < 2e-4,
                    "spread {spread} channel {channel}: {steady:?} expected {:?}",
                    expected.map(|gain| 0.5 * gain)
                );
            }
            let power = steady[0] * steady[0] + steady[1] * steady[1];
            let width = (steady[1] - steady[0]).abs() / (steady[0] + steady[1]);
            widths.push(width);
            powers.push(power);
            if spread != 0.0 {
                assert_eq!(runtime.source_itd(owner), reference_itd, "spread {spread}");
                assert_eq!(
                    runtime.source_head_shadow(owner),
                    reference_shadow,
                    "spread {spread}"
                );
                assert_eq!(
                    runtime.source_pinna_cue(owner),
                    reference_cue,
                    "spread {spread}"
                );
                assert_eq!(
                    runtime.source_lowpass(owner),
                    reference_lowpass,
                    "spread {spread}"
                );
            }
        }
        for pair in widths.windows(2) {
            assert!(pair[1] < pair[0], "width did not decrease: {widths:?}");
        }
        assert!(widths[0] > 0.4, "{widths:?}");
        assert!(
            widths[widths.len() - 1] < 1e-4,
            "360 not diffuse: {widths:?}"
        );
        for power in &powers {
            assert!(
                (power - powers[0]).abs() < 1e-4,
                "spread changed total power: {powers:?}"
            );
        }

        // `spatial_blend: Some(0.0)` is the 2D route and ignores spread exactly.
        let (blend_zero_out, _, _) = scalar_render(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spatial_blend = Some(0.0);
                descriptor.spread = 0.0;
            },
            &clip,
            1024,
        );
        let (blend_zero_wide_out, _, _) = scalar_render(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spatial_blend = Some(0.0);
                descriptor.spread = 360.0;
            },
            &clip,
            1024,
        );
        assert_eq!(
            sample_bits(&blend_zero_out),
            sample_bits(&blend_zero_wide_out)
        );
        // Partial blend: spread applies to the full-3D gains before the 3D/2D
        // interpolation (`1 - w + w * gain`).
        let weight = 0.5_f32;
        for spread in [0.0_f32, 180.0, 360.0] {
            let (out, _, _) = scalar_render(
                position,
                |descriptor| {
                    descriptor.near = 8.0;
                    descriptor.spatial_blend = Some(weight);
                    descriptor.spread = spread;
                },
                &clip,
                1024,
            );
            let widened = spread_spatial_gains(base_gains, spread);
            for channel in 0..2 {
                let expected = 0.5 * (1.0 - weight + weight * widened[channel]);
                assert!(
                    (out[1023][channel] - expected).abs() < 2e-4,
                    "blend spread {spread} channel {channel}: {:?} expected {expected}",
                    out[1023]
                );
            }
        }
        // A non-spatial source stays on the legacy 2D route for any spread.
        let (spatial_false_zero, _, _) = scalar_render(
            position,
            |descriptor| {
                descriptor.spatial = false;
                descriptor.spread = 0.0;
            },
            &clip,
            1024,
        );
        let (spatial_false_wide, _, _) = scalar_render(
            position,
            |descriptor| {
                descriptor.spatial = false;
                descriptor.spread = 360.0;
            },
            &clip,
            1024,
        );
        assert_eq!(
            sample_bits(&spatial_false_zero),
            sample_bits(&spatial_false_wide)
        );

        // `pan_stereo` stays a final balance applied after the widened pair.
        for (spread, pan) in [(360.0_f32, 0.5_f32), (180.0, -0.25)] {
            let (out, _, _) = scalar_render(
                position,
                |descriptor| {
                    descriptor.near = 8.0;
                    descriptor.spread = spread;
                    descriptor.pan_stereo = pan;
                },
                &clip,
                1024,
            );
            let expected = pan_channel_gains(spread_spatial_gains(base_gains, spread), pan);
            for channel in 0..2 {
                assert!(
                    (out[1023][channel] - 0.5 * expected[channel]).abs() < 2e-4,
                    "pan {pan} spread {spread} channel {channel}: {:?} expected {:?}",
                    out[1023],
                    expected.map(|gain| 0.5 * gain)
                );
            }
        }
        let (diffuse_pan, _, _) = scalar_render(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spread = 360.0;
                descriptor.pan_stereo = 0.5;
            },
            &clip,
            1024,
        );
        assert!(
            (diffuse_pan[1023][1] - 2.0 * diffuse_pan[1023][0]).abs() < 2e-4,
            "{:?}",
            diffuse_pan[1023]
        );

        // Cone gain scales the spread-widened pair uniformly.
        let (mut scene, mut runtime, owner) = scalar_fixture(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spread = 180.0;
            },
            clip.clone(),
        );
        let cone = AudioCone {
            inner_cone_degrees: 10.0,
            outer_cone_degrees: 60.0,
            outer_gain: 0.25,
        };
        scene.insert_component(owner, cone).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let cone_gain = runtime.source_cone_gain(owner).unwrap();
        assert!((cone_gain - 0.25).abs() < 1e-6, "{cone_gain}");
        let mut cone_out = vec![[0.0; 2]; 1024];
        runtime.render(&mut cone_out);
        let expected = spread_spatial_gains(base_gains, 180.0);
        for channel in 0..2 {
            let expected = 0.5 * cone_gain * expected[channel];
            assert!(
                (cone_out[1023][channel] - expected).abs() < 2e-4,
                "cone channel {channel}: {:?} expected {expected}",
                cone_out[1023]
            );
        }

        // Occlusion gain scales the same pair uniformly (the snapshot value is
        // injected directly so the composition does not depend on collider
        // geometry details already covered by extraction tests).
        let (occlusion_scene, mut occluded, occluded_owner) = scalar_fixture(
            position,
            |descriptor| {
                descriptor.near = 8.0;
                descriptor.spread = 180.0;
            },
            clip.clone(),
        );
        let mut occluded_snapshot = extract_scene_audio(&occlusion_scene, 1).unwrap();
        assert_eq!(occluded_snapshot.sources[0].owner, occluded_owner);
        occluded_snapshot.sources[0].occlusion_gain = 0.5;
        occluded
            .synchronize(&occluded_snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(occluded.source_occlusion(occluded_owner), Some(0.5));
        let mut occluded_out = vec![[0.0; 2]; 1024];
        occluded.render(&mut occluded_out);
        let spread_gains = spread_spatial_gains(base_gains, 180.0);
        for channel in 0..2 {
            let expected = 0.5 * 0.5 * spread_gains[channel];
            assert!(
                (occluded_out[1023][channel] - expected).abs() < 2e-4,
                "occlusion channel {channel}: {:?} expected {expected}",
                occluded_out[1023]
            );
        }
    }

    #[test]
    fn spread_sync_and_setter_apply_without_restart_and_validate() {
        let position = Vec3::new(5.0, 0.0, -5.0);
        let clip = Clip::new(48_000, vec![[0.5, 0.5]; 48_000]).unwrap();
        let (mut scene, mut runtime, owner) =
            scalar_fixture(position, |descriptor| descriptor.near = 8.0, clip.clone());
        assert_eq!(runtime.source_spread(owner), Some(0.0));
        let voice = runtime.source_voice_id(owner).unwrap();
        let mut before = vec![[0.0; 2]; 256];
        runtime.render(&mut before);
        let time = runtime.source_time(owner).unwrap();
        assert!(time > 0.0);
        let width = |frame: [f32; 2]| (frame[1] - frame[0]).abs() / (frame[0] + frame[1]);
        let before_width = width(before[255]);
        assert!(before_width > 0.3, "{before_width}");

        {
            let descriptor = scene.component_mut::<AudioSource>(owner).unwrap().unwrap();
            descriptor.spread = 180.0;
        }
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time));
        assert_eq!(runtime.source_spread(owner), Some(180.0));
        assert_eq!(runtime.voice_evictions(), 0);
        let mut widened = vec![[0.0; 2]; 256];
        runtime.render(&mut widened);
        let widened_width = width(widened[255]);
        assert!(
            widened_width < before_width - 0.05,
            "{before_width} -> {widened_width}"
        );
        let time_after = runtime.source_time(owner).unwrap();
        assert!(time_after > time);

        assert!(runtime.set_source_spread(owner, 360.0).unwrap());
        assert_eq!(runtime.source_spread(owner), Some(360.0));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time_after));
        let mut diffuse = vec![[0.0; 2]; 64];
        runtime.render(&mut diffuse);
        let last = diffuse[63];
        assert!((last[0] - last[1]).abs() < 1e-4, "{last:?}");
        let time_diffuse = runtime.source_time(owner).unwrap();
        assert!(time_diffuse > time_after);

        for invalid in [
            -0.001_f32,
            360.001,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert!(
                runtime.set_source_spread(owner, invalid).is_err(),
                "spread {invalid}"
            );
        }
        assert_eq!(runtime.source_spread(owner), Some(360.0));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time_diffuse));

        // Runtime preflight rejects a nonfinite/out-of-range snapshot spread
        // without changing the last-good source state.
        let mut snapshot = extract_scene_audio(&scene, 1).unwrap();
        snapshot.sources[0].descriptor.spread = 361.0;
        assert!(
            runtime
                .synchronize(&snapshot, |_| Ok(clip.clone()))
                .is_err()
        );
        assert_eq!(runtime.source_spread(owner), Some(360.0));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time_diffuse));

        let mut other_scene = SceneGraph::new(2);
        let absent = other_scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(runtime.source_spread(absent), None);
        assert!(!runtime.set_source_spread(absent, 90.0).unwrap());
    }

    #[test]
    fn doppler_level_and_blend_scale_or_disable_the_shift_without_restart() {
        let clip = doppler_clip();
        let raw = crate::compute_doppler_pitch_shift(
            [5.0, 0.0, 0.0],
            [-50.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        assert!(raw > 1.0);
        // Level 0: approaching motion still derives velocity but no pitch shift.
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .doppler_level = 0.0;
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_velocity(owner), Some([-50.0, 0.0, 0.0]));
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_doppler_level(owner), Some(0.0));

        // Level 0.5: linear blend between the raw factor and 1.
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .doppler_level = 0.5;
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let half = runtime.source_doppler_pitch(owner).unwrap();
        let expected_half = 1.0 + 0.5 * (raw - 1.0);
        assert!((half - expected_half).abs() < 1e-6);
        assert_eq!(runtime.source_pitch(owner), Some(half));
        assert!(half > 1.0 && half < raw);
        let voice = runtime.source_voice_id(owner).unwrap();
        let time = runtime.source_time(owner).unwrap();
        // Changing the level on resync rescales the next derived motion in place.
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .doppler_level = 1.0;
        move_audio_node(&mut scene, owner, Vec3::new(2.5, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let raw2 = crate::compute_doppler_pitch_shift(
            [2.5, 0.0, 0.0],
            [-25.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        assert_eq!(
            runtime.source_doppler_pitch(owner).unwrap().to_bits(),
            raw2.to_bits()
        );
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_time(owner), Some(time));
        // Level 0 disables the shift in place.
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .doppler_level = 0.0;
        move_audio_node(&mut scene, owner, Vec3::new(1.25, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));

        // spatial_blend scales the Doppler amount by its effective weight.
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .spatial_blend = Some(0.5);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        let blended = runtime.source_doppler_pitch(owner).unwrap();
        assert!((blended - expected_half).abs() < 1e-6);
        // Blend 0 behaves like a 2D source: unit Doppler.
        let (mut scene, owner, _) = doppler_scene(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, true);
        scene
            .component_mut::<AudioSource>(owner)
            .unwrap()
            .unwrap()
            .spatial_blend = Some(0.0);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        move_audio_node(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
        sync_at_scene(&mut runtime, &scene, 0.1, &clip);
        assert_eq!(runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(runtime.source_pitch(owner), Some(1.0));
    }

    #[test]
    fn authored_source_limit_is_independent_of_runtime_voice_capacity() {
        let clip = doppler_clip();
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let mut owners = Vec::new();
        for index in 0..2u16 {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(2.0 + f32::from(index), 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        priority: 10 + index,
                        ..Default::default()
                    },
                )
                .unwrap();
            owners.push(owner);
        }
        // The authored snapshot ceiling is independent of voice capacity: two
        // sources survive extraction while the runtime only has one voice, and
        // priority admission defers the lower-priority source instead of
        // extraction rejecting the over-capacity scene.
        let snapshot = extract_scene_audio(&scene, 128).unwrap();
        assert_eq!(snapshot.sources.len(), 2);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.voice_capacity(), 1);
        assert!(runtime.source_has_voice(owners[0]));
        assert_eq!(runtime.deferred_sources(), vec![owners[1]]);
    }

    fn seek_time_source(looping: bool) -> AudioSource {
        AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            ..Default::default()
        }
    }

    fn seek_time_fixture(
        looping: bool,
        frames: usize,
    ) -> (SceneGraph, NodeId, Vec<[f32; 2]>, Clip) {
        let samples: Vec<[f32; 2]> = (0..frames)
            .map(|index| {
                let value = (index + 1) as f32 * 0.1;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(48_000, samples.clone()).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, seek_time_source(looping))
            .unwrap();
        (scene, owner, samples, clip)
    }

    #[test]
    fn source_time_samples_seek_units_advance_wrap_and_keep_voice() {
        let rate = 48_000_u32;
        let (scene, owner, samples, clip) = seek_time_fixture(true, 4);
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let voice = runtime.source_voice_id(owner).unwrap();
        assert_eq!(runtime.sample_rate(), rate);
        assert_eq!(runtime.source_time(owner), Some(0.0));
        assert_eq!(runtime.source_time_samples(owner), Some(0));
        assert_eq!(runtime.source_clip_frames(owner), Some(4));
        assert_eq!(runtime.source_pending_seek_samples(owner), None);

        assert!(
            runtime
                .set_source_time(owner, 2.0 / f64::from(rate))
                .unwrap()
        );
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        assert_eq!(runtime.source_time(owner), Some(2.0 / f64::from(rate)));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        assert_eq!(runtime.source_pending_seek_samples(owner), None);
        let mut out = [[0.0; 2]; 2];
        runtime.render(&mut out);
        assert_eq!(out, [samples[2], samples[3]]);
        assert_eq!(runtime.source_time_samples(owner), Some(0));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        runtime.render(&mut [[0.0; 2]; 1]);
        assert_eq!(runtime.source_time_samples(owner), Some(1));
        assert_eq!(runtime.source_time(owner), Some(1.0 / f64::from(rate)));

        assert!(runtime.set_source_time_samples(owner, 3).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(3));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        let mut last = [[0.0; 2]; 1];
        runtime.render(&mut last);
        assert_eq!(last[0], samples[3]);
        assert_eq!(runtime.source_time_samples(owner), Some(0));
        // A target beyond the end clamps to the last playable frame (no modulo
        // wrap on the seek itself); the next frame advance wraps for a loop.
        assert!(runtime.set_source_time(owner, 100.0).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(3));
        assert_eq!(runtime.source_time(owner), Some(3.0 / f64::from(rate)));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        runtime.render(&mut last);
        assert_eq!(last[0], samples[3]);
        assert_eq!(runtime.source_time_samples(owner), Some(0));
        assert!(runtime.set_source_time_samples(owner, u64::MAX).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(3));
        // Invalid times are rejected before changing the cursor.
        for bad in [-0.001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(runtime.set_source_time(owner, bad).is_err());
        }
        assert_eq!(runtime.source_time_samples(owner), Some(3));
        // Unknown owners keep no state and return false/None.
        let mut other = SceneGraph::new(2);
        let stranger = other.spawn(None, Transform::default()).unwrap();
        assert_eq!(runtime.source_time(stranger), None);
        assert_eq!(runtime.source_time_samples(stranger), None);
        assert_eq!(runtime.source_pending_seek_samples(stranger), None);
        assert!(matches!(runtime.set_source_time(stranger, 0.5), Ok(false)));
        assert!(matches!(
            runtime.set_source_time_samples(stranger, 1),
            Ok(false)
        ));
        assert_eq!(runtime.source_time_samples(owner), Some(3));
    }

    #[test]
    fn source_time_seconds_round_trips_to_the_same_sample_frame() {
        let rate = 48_000_u32;
        let samples: Vec<[f32; 2]> = (0..128)
            .map(|index| {
                let value = (index % 7) as f32 * 0.1;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, samples).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, seek_time_source(true))
            .unwrap();
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        // These frames expose f64 `frame / rate * rate` values a hair below the
        // original frame; nearest-frame rounding keeps the round trip exact.
        for frame in [0_u64, 1, 15, 27, 49, 54, 61, 98, 127] {
            assert!(runtime.set_source_time_samples(owner, frame).unwrap());
            let seconds = runtime.source_time(owner).unwrap();
            assert_eq!(seconds, frame as f64 / f64::from(rate));
            assert!(runtime.set_source_time(owner, seconds).unwrap());
            assert_eq!(
                runtime.source_time_samples(owner),
                Some(frame),
                "seconds round trip for frame {frame}"
            );
        }
        // Fractional targets round to the nearest frame (half away from zero).
        for (half_frames, frame) in [(0.5, 1_u64), (1.5, 2), (0.499, 0)] {
            assert!(
                runtime
                    .set_source_time(owner, half_frames / f64::from(rate))
                    .unwrap()
            );
            assert_eq!(runtime.source_time_samples(owner), Some(frame));
        }
    }

    #[test]
    fn source_seek_while_paused_and_non_looping_end_clamps_to_last_frame() {
        let rate = 48_000_u32;
        let (scene, owner, samples, clip) = seek_time_fixture(false, 4);
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let voice = runtime.source_voice_id(owner).unwrap();
        assert!(runtime.set_source_paused(owner, true).unwrap());
        assert!(runtime.set_source_time_samples(owner, 2).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        let mut paused = [[1.0; 2]; 2];
        runtime.render(&mut paused);
        assert_eq!(paused, [[0.0; 2]; 2]);
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        assert!(runtime.set_source_paused(owner, false).unwrap());
        let mut out = [[0.0; 2]; 2];
        runtime.render(&mut out);
        assert_eq!(out, [samples[2], samples[3]]);
        assert_eq!(
            runtime.source_time_samples(owner),
            None,
            "one-shot released after the last frame"
        );
        assert_eq!(runtime.source_voice_id(owner), None);
        assert_eq!(runtime.source_time(owner), None);

        // A non-looping target past the end clamps to the last playable frame
        // and the voice releases after playing it.
        let (scene, owner, samples, clip) = seek_time_fixture(false, 4);
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let voice = runtime.source_voice_id(owner).unwrap();
        assert!(runtime.set_source_time(owner, 10.0).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(3));
        assert_eq!(runtime.source_voice_id(owner), Some(voice));
        let mut out = [[0.0; 2]; 1];
        runtime.render(&mut out);
        assert_eq!(out[0], samples[3]);
        assert_eq!(runtime.source_time_samples(owner), None);
        assert_eq!(runtime.source_voice_id(owner), None);
    }

    #[test]
    fn source_pending_seek_applies_on_deferred_and_stopped_start_and_stop_clears_it() {
        let rate = 48_000_u32;
        let samples: Vec<[f32; 2]> = (0..8)
            .map(|index| {
                let value = (index + 1) as f32 * 0.1;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, samples.clone()).unwrap();
        let mut scene = SceneGraph::new(2);
        let high = scene.spawn(None, Transform::default()).unwrap();
        let low = scene.spawn(None, Transform::default()).unwrap();
        let source = |priority: u16| AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            priority,
            ..Default::default()
        };
        scene.insert_component(high, source(10)).unwrap();
        scene.insert_component(low, source(20)).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(runtime.is_source_playing(high));
        assert!(!runtime.is_source_playing(low));
        assert_eq!(runtime.deferred_sources(), vec![low]);
        assert_eq!(runtime.source_time(low), None);

        // A pending seek on a capacity-deferred source is readable immediately
        // and is applied when a later resync admits it into the freed seat.
        assert!(runtime.set_source_time_samples(low, 5).unwrap());
        assert_eq!(runtime.source_time_samples(low), Some(5));
        assert_eq!(runtime.source_time(low), Some(5.0 / f64::from(rate)));
        assert_eq!(runtime.source_pending_seek_samples(low), Some(5));
        assert_eq!(runtime.source_time_samples(high), Some(0));

        assert!(runtime.stop_source(high).unwrap());
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(runtime.is_source_playing(low));
        assert!(runtime.deferred_sources().is_empty());
        assert_eq!(runtime.source_time_samples(low), Some(5));
        assert_eq!(runtime.source_pending_seek_samples(low), None);
        let mut out = [[0.0; 2]; 1];
        runtime.render(&mut out);
        assert_eq!(out[0], samples[5]);
        assert_eq!(runtime.source_time_samples(low), Some(6));
        // Drop the stopped higher-priority source from the scene so later
        // revision restarts cannot re-admit it ahead of `low`.
        scene.remove_subtree(high).unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();

        // A stopped source waits for the next playback start (a new publication
        // revision here) and then begins at the pending target.
        assert!(runtime.stop_source(low).unwrap());
        assert_eq!(runtime.source_time(low), None);
        assert!(runtime.set_source_time(low, 2.0 / f64::from(rate)).unwrap());
        assert_eq!(runtime.source_time_samples(low), Some(2));
        assert_eq!(runtime.source_pending_seek_samples(low), Some(2));
        let mut silent = [[1.0; 2]; 1];
        runtime.render(&mut silent);
        assert_eq!(silent, [[0.0; 2]]);
        assert_eq!(runtime.source_time_samples(low), Some(2));
        runtime
            .synchronize_published(&snapshot, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_time_samples(low), Some(2));
        assert_eq!(runtime.source_pending_seek_samples(low), None);
        runtime.render(&mut out);
        assert_eq!(out[0], samples[2]);
        assert_eq!(runtime.source_time_samples(low), Some(3));

        // An explicit stop discards a pending seek: the next start begins at
        // the playable start rather than the discarded target.
        assert!(runtime.stop_source(low).unwrap());
        assert!(runtime.set_source_time_samples(low, 4).unwrap());
        assert_eq!(runtime.source_pending_seek_samples(low), Some(4));
        assert!(runtime.stop_source(low).unwrap());
        assert_eq!(runtime.source_pending_seek_samples(low), None);
        assert_eq!(runtime.source_time(low), None);
        runtime
            .synchronize_published(&snapshot, |_| Ok(3), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_time_samples(low), Some(0));
        runtime.render(&mut out);
        assert_eq!(out[0], samples[0]);
    }

    #[test]
    fn source_time_samples_seek_clamps_to_active_range_for_live_and_pending() {
        let rate = 48_000_u32;
        let (mut scene, owner, samples, clip) = seek_time_fixture(true, 8);
        scene
            .insert_component(
                owner,
                AudioRange {
                    start_seconds: 2.0 / rate as f32,
                    end_seconds: 5.0 / rate as f32,
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        let mut runtime = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        runtime
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        // Live seeks clamp into the range in absolute clip frames.
        assert!(runtime.set_source_time_samples(owner, 0).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        assert!(runtime.set_source_time_samples(owner, 99).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(4));
        assert_eq!(runtime.source_time(owner), Some(4.0 / f64::from(rate)));
        let mut out = [[0.0; 2]; 2];
        runtime.render(&mut out);
        assert_eq!(out, [samples[4], samples[2]]);
        // Pending seeks are normalised through the range immediately and the
        // started voice keeps the same clamped target.
        assert!(runtime.stop_source(owner).unwrap());
        assert!(runtime.set_source_time_samples(owner, 1).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(2));
        assert_eq!(runtime.source_pending_seek_samples(owner), Some(2));
        assert!(runtime.set_source_time_samples(owner, 7).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(4));
        assert!(runtime.set_source_time(owner, 10.0).unwrap());
        assert_eq!(runtime.source_time_samples(owner), Some(4));
        runtime
            .synchronize_published(&snapshot, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_time_samples(owner), Some(4));
        runtime.render(&mut out);
        assert_eq!(out, [samples[4], samples[2]]);
    }

    #[test]
    fn source_seek_resets_authored_filter_history_and_readbacks_are_pure() {
        use crate::audio_scene::AudioLowPassFilter;
        let rate = 48_000_u32;
        let samples: Vec<[f32; 2]> = (0..64)
            .map(|index| {
                let value = (index as f32 * 0.5).sin() * 0.8;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, samples).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: false,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioLowPassFilter {
                    cutoff_hz: 400.0,
                    resonance: 1.0,
                    ..AudioLowPassFilter::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();

        // A seek resets the authored low-pass history: a primed, seeked voice
        // renders the same bits as a fresh voice seeked before any render.
        let mut primed = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        primed.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
        primed.render(&mut [[0.0; 2]; 16]);
        assert!(primed.set_source_time_samples(owner, 0).unwrap());
        let mut primed_out = vec![[0.0; 2]; 8];
        primed.render(&mut primed_out);
        let mut fresh = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        fresh.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
        assert!(fresh.set_source_time_samples(owner, 0).unwrap());
        let mut fresh_out = vec![[0.0; 2]; 8];
        fresh.render(&mut fresh_out);
        assert_eq!(sample_bits(&primed_out), sample_bits(&fresh_out));

        // Read-only introspection and time getters never alter legacy output.
        let mut control = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        control
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        let mut probed = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        probed.synchronize(&snapshot, |_| Ok(clip.clone())).unwrap();
        for _ in 0..6 {
            assert_eq!(probed.sample_rate(), rate);
            assert_eq!(probed.source_clip_frames(owner), Some(64));
            assert_eq!(probed.source_pending_seek_samples(owner), None);
            assert!(probed.source_time(owner).is_some());
            assert!(probed.source_time_samples(owner).is_some());
            let mut a = [[0.0; 2]; 4];
            let mut b = [[0.0; 2]; 4];
            control.render(&mut a);
            probed.render(&mut b);
            assert_eq!(sample_bits(&a), sample_bits(&b));
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers custom low-pass curve distance interpolation, non-spatial t=0, local mutations and the legacy empty-curve restore"
    )]
    fn custom_lowpass_curve_resolves_distance_and_local_mutations() {
        use crate::audio_scene::AudioLowPassFilter;
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        let listener_state = AudioListener::default();
        scene.insert_component(listener, listener_state).unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 3.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let low = AudioLowPassFilter {
            cutoff_hz: 1_000.0,
            resonance: 1.0,
            custom_cutoff_curve: vec![1.0, 0.5, 0.25],
        };
        scene.insert_component(owner, low.clone()).unwrap();
        let clip = spatial_sine_clip(200.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        runtime
            .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();

        // 3 m in the 1..5 m window: t = 0.5 -> 500 Hz applied to both the
        // authored biquad and the combined spatial low-pass.
        assert_eq!(runtime.source_lowpass(owner), Some(500.0));
        let filters = runtime.source_filters(owner).unwrap();
        let applied = filters.low_pass.as_ref().unwrap();
        assert_eq!(applied.cutoff_hz, 1_000.0);
        assert_eq!(applied.custom_cutoff_curve, vec![1.0, 0.5, 0.25]);
        assert_eq!(applied.applied_cutoff_hz, Some(500.0));
        assert_eq!(applied.applied_cutoff_hz(), 500.0);

        // Moving through synchronize tracks t: near (t=0), far (t=1) and the
        // clamped regions outside the authored range.
        for (x, cutoff) in [
            (1.0_f32, 1_000.0_f32),
            (5.0, 250.0),
            (7.0, 250.0),
            (0.25, 1_000.0),
            (3.0, 500.0),
        ] {
            move_audio_node(&mut scene, owner, Vec3::X * x);
            runtime
                .synchronize(&extract_scene_audio(&scene, 1).unwrap(), |_| {
                    Ok(clip.clone())
                })
                .unwrap();
            assert_eq!(
                runtime.source_lowpass(owner),
                Some(cutoff),
                "distance {x} m"
            );
            assert_eq!(
                runtime
                    .source_filters(owner)
                    .unwrap()
                    .low_pass
                    .unwrap()
                    .applied_cutoff_hz,
                Some(cutoff),
                "distance {x} m"
            );
        }

        // Local range changes recompute the curve from the new near/far window:
        // 3 m with far = 3 is t = 1.
        assert!(runtime.set_source_range(owner, 1.0, 3.0).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(250.0));
        assert_eq!(
            runtime
                .source_filters(owner)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(250.0)
        );
        assert!(runtime.set_source_range(owner, 1.0, 5.0).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(500.0));

        // Non-spatial sources use t = 0 (first anchor) for the authored biquad
        // and bypass the spatial low-pass; toggling spatial back re-derives t.
        assert!(runtime.set_source_spatial(owner, false).unwrap());
        assert_eq!(runtime.source_lowpass(owner), None);
        assert_eq!(
            runtime
                .source_filters(owner)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(1_000.0)
        );
        assert!(runtime.set_source_spatial(owner, true).unwrap());
        assert_eq!(runtime.source_lowpass(owner), Some(500.0));
        assert_eq!(
            runtime
                .source_filters(owner)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(500.0)
        );

        // A snapshot with spatial = false reads t = 0 from the first anchor
        // rather than the listener distance.
        let mut non_spatial = extract_scene_audio(&scene, 1).unwrap();
        non_spatial.sources[0].descriptor.spatial = false;
        non_spatial.sources[0]
            .filters
            .low_pass
            .as_mut()
            .unwrap()
            .custom_cutoff_curve = vec![0.25, 1.0];
        runtime
            .synchronize(&non_spatial, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_lowpass(owner), None);
        assert_eq!(
            runtime
                .source_filters(owner)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(250.0)
        );

        // An empty curve removes the distance dependence exactly: the filter
        // returns to its authored 1000 Hz cutoff and the spatial cutoff is the
        // legacy air-absorption one (air at 3 m, nothing else).
        let mut legacy = non_spatial;
        legacy.sources[0].descriptor.spatial = true;
        legacy.sources[0]
            .filters
            .low_pass
            .as_mut()
            .unwrap()
            .custom_cutoff_curve = Vec::new();
        runtime.synchronize(&legacy, |_| Ok(clip.clone())).unwrap();
        let air = voxy_audio::air_absorption_lowpass_cutoff_hz_at(
            [0.0; 3],
            [3.0, 0.0, 0.0],
            1.0,
            listener_state.temperature_c,
            listener_state.humidity_percent,
            listener_state.pressure_kpa,
        )
        .unwrap()
        .unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(air));
        let legacy_low = runtime.source_filters(owner).unwrap().low_pass.unwrap();
        assert_eq!(legacy_low.cutoff_hz, 1_000.0);
        assert!(legacy_low.custom_cutoff_curve.is_empty());
        assert_eq!(legacy_low.applied_cutoff_hz, None);
    }

    #[test]
    fn custom_lowpass_curve_combines_with_air_absorption_and_occlusion() {
        use crate::audio_scene::AudioLowPassFilter;
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        let listener_state = AudioListener::default();
        scene.insert_component(listener, listener_state).unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 100.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 200.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        // A constant top multiplier: the curve cutoff is the authored 20 kHz
        // max and does not lower the ~4 kHz air-absorption cutoff at 100 m.
        scene
            .insert_component(
                owner,
                AudioLowPassFilter {
                    cutoff_hz: 20_000.0,
                    resonance: 1.0,
                    custom_cutoff_curve: vec![1.0],
                },
            )
            .unwrap();
        let clip = spatial_sine_clip(200.0, 4_800);
        let mut runtime = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot = extract_scene_audio(&scene, 1).unwrap();
        runtime
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        let air = voxy_audio::air_absorption_lowpass_cutoff_hz_at(
            [0.0; 3],
            [100.0, 0.0, 0.0],
            1.0,
            listener_state.temperature_c,
            listener_state.humidity_percent,
            listener_state.pressure_kpa,
        )
        .unwrap()
        .unwrap();
        assert!(air < 20_000.0, "air cutoff {air}");
        assert_eq!(runtime.source_lowpass(owner), Some(air));
        assert_eq!(
            runtime
                .source_filters(owner)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(20_000.0)
        );

        // The occlusion muffle cutoff combines with air absorption and the
        // curve cutoff by min.
        let mut occluded = snapshot.clone();
        occluded.sources[0].occlusion_gain = 0.5; // 2400 Hz muffle
        runtime
            .synchronize(&occluded, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(2_400.0));
        occluded.sources[0].occlusion_gain = 0.05; // clamps to the 600 Hz floor
        runtime
            .synchronize(&occluded, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            runtime.source_lowpass(owner),
            Some(OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ)
        );
        // A lower curve cutoff now wins over the occluded muffle.
        occluded.sources[0]
            .filters
            .low_pass
            .as_mut()
            .unwrap()
            .custom_cutoff_curve = vec![0.01];
        runtime
            .synchronize(&occluded, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(200.0));

        // At the near bound, air absorption bypasses and the curve cutoff is
        // the only spatial low-pass.
        let mut near = snapshot;
        near.sources[0].position = [1.0, 0.0, 0.0];
        runtime.synchronize(&near, |_| Ok(clip.clone())).unwrap();
        assert_eq!(runtime.source_lowpass(owner), Some(20_000.0));
    }
}

#[path = "audio_runtime_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{SceneAudioCheckpoint, SceneAudioCheckpointLimits};

#[cfg(test)]
mod rolloff_volume_tests;

#[cfg(test)]
mod custom_rolloff_tests;
