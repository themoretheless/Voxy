//! `FiltersWire` conversions split out of `audio_runtime_checkpoint.rs` to
//! keep the checkpoint module within the source line budget.

use super::*;
use voxy_audio::{
    ChorusFilterCheckpoint, DistortionFilterCheckpoint, EchoFilterCheckpoint,
    FilterBiquadCheckpoint, ReverbFilterCheckpoint, VoiceFilterCheckpoint,
};

impl From<VoiceFilterCheckpoint> for FiltersWire {
    fn from(filters: VoiceFilterCheckpoint) -> Self {
        Self {
            low_pass: filters.low_pass.map(|biquad| FilterBiquadWire {
                cutoff_hz: biquad.cutoff_hz,
                resonance: biquad.resonance,
                state: biquad.state,
                custom_cutoff_curve: biquad.custom_cutoff_curve,
                applied_cutoff_hz: biquad.applied_cutoff_hz,
            }),
            high_pass: filters.high_pass.map(|biquad| FilterBiquadWire {
                cutoff_hz: biquad.cutoff_hz,
                resonance: biquad.resonance,
                state: biquad.state,
                custom_cutoff_curve: Vec::new(),
                applied_cutoff_hz: None,
            }),
            distortion: filters.distortion.map(|distortion| DistortionFilterWire {
                distortion_level: distortion.distortion_level,
            }),
            echo: filters.echo.map(|echo| EchoFilterWire {
                delay_ms: echo.delay_ms,
                decay_ratio: echo.decay_ratio,
                wet_mix: echo.wet_mix,
                dry_mix: echo.dry_mix,
                index: echo.index,
                state: echo.state,
            }),
            chorus: filters.chorus.map(|chorus| ChorusFilterWire {
                delay_ms: chorus.delay_ms,
                rate_hz: chorus.rate_hz,
                depth: chorus.depth,
                wet_mix: chorus.wet_mix,
                dry_mix: chorus.dry_mix,
                spread_degrees: chorus.spread_degrees,
                feedback: (f32::from_bits(chorus.feedback) != 0.0).then_some(chorus.feedback),
                wet_mix_2: (f32::from_bits(chorus.wet_mix_2) != 0.0).then_some(chorus.wet_mix_2),
                wet_mix_3: (f32::from_bits(chorus.wet_mix_3) != 0.0).then_some(chorus.wet_mix_3),
                phase: chorus.phase,
                index: chorus.index,
                state: chorus.state,
            }),
            reverb_filter: filters.reverb_filter.map(|filter| ReverbFilterWire {
                dry_level: filter.dry_level,
                room: filter.room,
                room_hf: filter.room_hf,
                decay_time: filter.decay_time,
                decay_hf_ratio: filter.decay_hf_ratio,
                reflections_level: filter.reflections_level,
                reflections_delay: filter.reflections_delay,
                reverb_level: filter.reverb_level,
                reverb_delay: filter.reverb_delay,
                diffusion: filter.diffusion,
                density: filter.density,
                hf_reference: filter.hf_reference,
                lf_reference: filter.lf_reference,
                state: filter.state,
            }),
        }
    }
}
impl From<FiltersWire> for VoiceFilterCheckpoint {
    fn from(filters: FiltersWire) -> Self {
        Self {
            low_pass: filters.low_pass.map(|biquad| FilterBiquadCheckpoint {
                cutoff_hz: biquad.cutoff_hz,
                resonance: biquad.resonance,
                state: biquad.state,
                custom_cutoff_curve: biquad.custom_cutoff_curve,
                applied_cutoff_hz: biquad.applied_cutoff_hz,
            }),
            high_pass: filters.high_pass.map(|biquad| FilterBiquadCheckpoint {
                cutoff_hz: biquad.cutoff_hz,
                resonance: biquad.resonance,
                state: biquad.state,
                custom_cutoff_curve: Vec::new(),
                applied_cutoff_hz: None,
            }),
            distortion: filters
                .distortion
                .map(|distortion| DistortionFilterCheckpoint {
                    distortion_level: distortion.distortion_level,
                }),
            echo: filters.echo.map(|echo| EchoFilterCheckpoint {
                delay_ms: echo.delay_ms,
                decay_ratio: echo.decay_ratio,
                wet_mix: echo.wet_mix,
                dry_mix: echo.dry_mix,
                index: echo.index,
                state: echo.state,
            }),
            chorus: filters.chorus.map(|chorus| ChorusFilterCheckpoint {
                delay_ms: chorus.delay_ms,
                rate_hz: chorus.rate_hz,
                depth: chorus.depth,
                wet_mix: chorus.wet_mix,
                dry_mix: chorus.dry_mix,
                spread_degrees: chorus.spread_degrees,
                feedback: chorus.feedback.unwrap_or_else(|| 0.0_f32.to_bits()),
                wet_mix_2: chorus.wet_mix_2.unwrap_or_else(|| 0.0_f32.to_bits()),
                wet_mix_3: chorus.wet_mix_3.unwrap_or_else(|| 0.0_f32.to_bits()),
                phase: chorus.phase,
                index: chorus.index,
                state: chorus.state,
            }),
            reverb_filter: filters.reverb_filter.map(|filter| ReverbFilterCheckpoint {
                dry_level: filter.dry_level,
                room: filter.room,
                room_hf: filter.room_hf,
                decay_time: filter.decay_time,
                decay_hf_ratio: filter.decay_hf_ratio,
                reflections_level: filter.reflections_level,
                reflections_delay: filter.reflections_delay,
                reverb_level: filter.reverb_level,
                reverb_delay: filter.reverb_delay,
                diffusion: filter.diffusion,
                density: filter.density,
                hf_reference: filter.hf_reference,
                lf_reference: filter.lf_reference,
                state: filter.state,
            }),
        }
    }
}
