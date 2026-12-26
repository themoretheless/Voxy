//! Native event-loop cadence is independent of the fixed simulation step.
use std::{
    str::FromStr,
    time::{Duration, Instant},
};
use winit::event_loop::ControlFlow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Presentation {
    #[default]
    Vsync,
    Unthrottled,
}
impl FromStr for Presentation {
    type Err = crate::EditorError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "vsync" => Ok(Self::Vsync),
            "unthrottled" => Ok(Self::Unthrottled),
            _ => Err("VOXY_EDITOR_PRESENTATION must be vsync or unthrottled".into()),
        }
    }
}
impl Presentation {
    pub(crate) fn from_environment() -> Result<Self, crate::EditorError> {
        match std::env::var("VOXY_EDITOR_PRESENTATION") {
            Ok(value) => value.parse(),
            Err(std::env::VarError::NotPresent) => Ok(Self::default()),
            Err(error) => Err(error.to_string().into()),
        }
    }
    pub(crate) fn apply(
        self,
        host: &mut voxy_render::SceneSurface,
    ) -> Result<(), crate::EditorError> {
        if self == Self::Unthrottled {
            let mode = host
                .enable_unthrottled_presentation()
                .map_err(|error| error.to_string())?;
            println!("EDITOR PRESENTATION requested=unthrottled selected={mode:?}");
        }
        Ok(())
    }
}

/// A hidden Metal surface can fail acquisition immediately even when winit
/// still reports a drawable window. Back off after the attempt, without
/// postponing the deadline every time another input event arrives.
pub(crate) fn control_flow(
    drawable: bool,
    outcome: Option<voxy_render::RenderOutcome>,
    now: Instant,
) -> ControlFlow {
    use voxy_render::RenderOutcome::{
        SkippedOccluded, SkippedTimeout, SkippedValidation, Suspended,
    };
    let delay = match (drawable, outcome) {
        (false, _) | (_, Some(SkippedOccluded | Suspended)) => 50,
        (_, Some(SkippedTimeout | SkippedValidation)) => 8,
        _ => return ControlFlow::Poll,
    };
    ControlFlow::WaitUntil(now + Duration::from_millis(delay))
}

pub(crate) fn redraw_due(flow: ControlFlow, now: Instant) -> bool {
    !matches!(flow, ControlFlow::WaitUntil(deadline) if deadline > now)
}

/// Observe actual scanout in the opt-in model reload scenario. Keep the
/// interactive editor free of timestamp subscriptions and per-frame I/O.
#[derive(Debug, Default)]
pub(crate) struct ReloadDisplay {
    trace: Option<voxy_render::DisplayTimestamps>,
    configuration: serde_json::Value,
    skipped: u64,
    resized: bool,
}

impl ReloadDisplay {
    pub(crate) fn attach(&mut self, host: &voxy_render::SceneSurface) {
        let info = host.adapter_info();
        self.configuration = serde_json::json!({
            "resolution": host.configured_size(),
            "adapter": info.name,
            "backend": format!("{:?}", info.backend),
            "device_type": format!("{:?}", info.device_type),
            "present_mode": format!("{:?}", host.configured_present_mode()),
        });
        self.trace = host.trace_display(32768);
    }

    pub(crate) fn observe(
        &mut self,
        host: &voxy_render::SceneSurface,
        outcome: voxy_render::RenderOutcome,
    ) {
        self.resized |= host.configured_size() != (1920, 1080);
        self.skipped += u64::from(outcome != voxy_render::RenderOutcome::Presented);
    }

    pub(crate) fn report(mut self, frames: u64) -> Result<(), Box<dyn std::error::Error>> {
        let display = self
            .trace
            .map(|trace| {
                trace.read_submitted(
                    u32::try_from(frames).map_err(|e| e.to_string())?,
                    std::time::Duration::from_secs(3),
                )
            })
            .transpose()?;
        self.configuration["frames"] = frames.into();
        self.configuration["skipped"] = self.skipped.into();
        self.configuration["resized"] = self.resized.into();
        self.configuration["display_seconds"] = display.into();
        println!("MODEL DISPLAY {}", self.configuration);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_redraws_respect_the_deadline_even_with_pending_input() {
        use voxy_render::RenderOutcome::{
            Presented, Reconfigured, SkippedOccluded, SkippedTimeout, SkippedValidation, Suspended,
        };
        let now = Instant::now();
        for (drawable, outcome, delay) in [
            (true, SkippedOccluded, 50),
            (true, Suspended, 50),
            (false, Presented, 50),
            (true, SkippedTimeout, 8),
            (true, SkippedValidation, 8),
        ] {
            let flow = control_flow(drawable, Some(outcome), now);
            for ms in 0..delay {
                assert!(!redraw_due(flow, now + Duration::from_millis(ms)));
            }
            assert!(redraw_due(flow, now + Duration::from_millis(delay)));
        }
        for outcome in [None, Some(Presented), Some(Reconfigured)] {
            assert_eq!(control_flow(true, outcome, now), ControlFlow::Poll);
        }
        assert!(redraw_due(ControlFlow::Poll, now));
    }

    #[test]
    fn presentation_configuration_is_explicit_and_rejects_unknown_values() {
        assert_eq!(Presentation::default(), Presentation::Vsync);
        assert_eq!(
            "vsync".parse::<Presentation>().unwrap(),
            Presentation::Vsync
        );
        assert_eq!(
            "unthrottled".parse::<Presentation>().unwrap(),
            Presentation::Unthrottled
        );
        for invalid in ["", "auto", "120", "unlimited", "VSYNC"] {
            assert!(invalid.parse::<Presentation>().is_err());
        }
    }
}
