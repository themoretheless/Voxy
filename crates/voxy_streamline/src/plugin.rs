//! [`voxy_render::UpscalerPlugin`] backed by NVIDIA Streamline (DLSS SR/DLAA,
//! Ray Reconstruction, DLSS 5 neural rendering, Multi Frame Generation, Reflex).
use crate::{
    DlssQuality, DlssRenderSize, FrameGenerationState, ReflexMode, StreamlineFeatures,
    StreamlineRuntime, render_policy,
};
use voxy_render::{
    FrameGenerationMode, LatencyMode, SuperResolutionMode, UpscalerCapabilities, UpscalerPlugin,
    UpscalingSettings,
};

/// Which SDK features the selected adapter reported as supported.
#[derive(Clone, Copy, Debug, Default)]
pub struct SupportedFeatures(pub StreamlineFeatures);

/// Streamline-backed plugin for one viewport.
#[derive(Debug)]
pub struct StreamlinePlugin {
    runtime: StreamlineRuntime,
    viewport: u32,
    supported: StreamlineFeatures,
    fg_state: FrameGenerationState,
    hdr: bool,
}

impl StreamlinePlugin {
    /// Wrap an initialized runtime whose device is already registered.
    /// `supported` must come from SDK support queries for the selected adapter;
    /// `fg_state` from [`StreamlineRuntime::frame_generation_state`].
    #[must_use]
    pub const fn new(
        runtime: StreamlineRuntime,
        viewport: u32,
        supported: SupportedFeatures,
        fg_state: FrameGenerationState,
        hdr: bool,
    ) -> Self {
        Self {
            runtime,
            viewport,
            supported: supported.0,
            fg_state,
            hdr,
        }
    }
    pub const fn runtime(&mut self) -> &mut StreamlineRuntime {
        &mut self.runtime
    }
    /// Refresh after device/adapter change or swapchain recreation.
    pub const fn update_frame_generation_state(&mut self, state: FrameGenerationState) {
        self.fg_state = state;
    }
}

const fn dlss_quality(mode: SuperResolutionMode) -> Option<DlssQuality> {
    Some(match mode {
        SuperResolutionMode::Off => return None,
        SuperResolutionMode::UltraPerformance => DlssQuality::UltraPerformance,
        SuperResolutionMode::Performance => DlssQuality::Performance,
        SuperResolutionMode::Balanced => DlssQuality::Balanced,
        SuperResolutionMode::Quality => DlssQuality::Quality,
        SuperResolutionMode::UltraQuality => DlssQuality::UltraQuality,
        SuperResolutionMode::Native => DlssQuality::Dlaa,
    })
}

impl UpscalerPlugin for StreamlinePlugin {
    fn name(&self) -> &'static str {
        "streamline"
    }

    fn capabilities(&self) -> UpscalerCapabilities {
        UpscalerCapabilities {
            super_resolution: self.supported.super_resolution,
            ray_reconstruction: self.supported.ray_reconstruction,
            neural_rendering: self.supported.neural_rendering,
            latency: self.supported.reflex,
            frame_generation: render_policy::capabilities(
                &self.fg_state,
                self.supported.frame_generation,
            ),
        }
    }

    fn configure(
        &mut self,
        settings: &UpscalingSettings,
        output: [u32; 2],
    ) -> Result<[u32; 2], String> {
        let reflex = match settings.latency {
            LatencyMode::Off => ReflexMode::Off,
            LatencyMode::LowLatency => ReflexMode::LowLatency,
            LatencyMode::Boost => ReflexMode::Boost,
        };
        if self.supported.reflex {
            self.runtime
                .configure_reflex(reflex, 0)
                .map_err(|e| format!("reflex: {e:?}"))?;
        }
        let mut render = output;
        if let Some(quality) = dlss_quality(settings.super_resolution) {
            let size = self
                .runtime
                .configure_dlss(
                    self.viewport,
                    quality,
                    DlssRenderSize {
                        width: output[0],
                        height: output[1],
                    },
                    self.hdr,
                )
                .map_err(|e| format!("dlss: {e:?}"))?;
            render = [size.width, size.height];
        }
        // Neural rendering (DLSS 5) shares SR's input resolution; per-frame
        // evaluation goes through `neural_rendering::NeuralFrame`.
        if settings.frame_generation != FrameGenerationMode::Off || self.supported.frame_generation
        {
            self.runtime
                .configure_renderer_frame_generation(
                    self.viewport,
                    settings.frame_generation,
                    &self.fg_state,
                    self.supported.frame_generation,
                    reflex != ReflexMode::Off,
                )
                .map_err(|e| format!("frame generation: {e:?}"))?;
        }
        Ok(render)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sr_mode_maps_to_sdk_quality() {
        assert_eq!(dlss_quality(SuperResolutionMode::Off), None);
        assert_eq!(
            dlss_quality(SuperResolutionMode::Native),
            Some(DlssQuality::Dlaa)
        );
        assert_eq!(
            dlss_quality(SuperResolutionMode::Quality),
            Some(DlssQuality::Quality)
        );
    }
}
