//! Native mobile ABI boundary; the engine and shared application forbid unsafe.

#[cfg(any(all(target_os = "android", not(feature = "game")), target_os = "ios"))]
fn run(event_loop: winit::event_loop::EventLoop<()>) {
    let result = voxy_shell::SceneApp::new(false).and_then(|app| app.run(event_loop));
    if let Err(error) = result {
        eprintln!("Voxy mobile error: {error}");
    }
}

#[cfg(all(target_os = "android", feature = "game"))]
mod game;

/// `NativeActivity` glue entrypoint. Owns the Android event-loop thread.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "Rust" fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        #[cfg(feature = "game")]
        let source = app.clone();
        match winit::event_loop::EventLoop::builder()
            .with_android_app(app)
            .build()
        {
            #[cfg(not(feature = "game"))]
            Ok(event_loop) => run(event_loop),
            #[cfg(feature = "game")]
            Ok(event_loop) => {
                if let Err(error) = game::launch(&source, event_loop) {
                    eprintln!("Voxy Android game error: {error}");
                    #[cfg(feature = "game-qa")]
                    if let Some(path) = source.internal_data_path() {
                        let _ = std::fs::write(path.join("qa-error.txt"), error);
                    }
                }
            }
            Err(error) => eprintln!("Voxy Android event-loop error: {error}"),
        }
    }));
    if result.is_err() {
        eprintln!("Voxy Android main panicked");
    }
}

/// Called exactly once by the iOS executable's main function, on the main thread.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn voxy_ios_main() {
    let result = std::panic::catch_unwind(|| match winit::event_loop::EventLoop::new() {
        Ok(event_loop) => run(event_loop),
        Err(error) => eprintln!("Voxy iOS event-loop error: {error}"),
    });
    if result.is_err() {
        eprintln!("Voxy iOS main panicked");
    }
}

/// Platform thermal state reported by iOS (`NSProcessInfoThermalState`) or Android (`ADPF`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MobileThermalState {
    Nominal,
    Fair,
    Serious,
    Critical,
}

impl MobileThermalState {
    /// Returns `(render_resolution_scale, target_fps)` for adaptive mobile power management.
    #[must_use]
    pub const fn quality_budget(self) -> (f32, u32) {
        match self {
            Self::Nominal => (1.0, 60),
            Self::Fair => (0.85, 60),
            Self::Serious => (0.70, 45),
            Self::Critical => (0.50, 30),
        }
    }

    /// Combines thermal state with battery charge level `battery_level` $\in [0.0, 1.0]$ and
    /// `is_charging` status to select a power-saving `(render_resolution_scale, target_fps)` budget.
    #[must_use]
    pub fn battery_aware_quality_budget(self, battery_level: f32, is_charging: bool) -> (f32, u32) {
        let (base_scale, base_fps) = self.quality_budget();
        if is_charging || !battery_level.is_finite() {
            return (base_scale, base_fps);
        }
        let lvl = battery_level.clamp(0.0, 1.0);
        if lvl <= 0.15 {
            ((base_scale * 0.75).max(0.50), base_fps.min(30))
        } else if lvl <= 0.30 {
            ((base_scale * 0.88).max(0.50), base_fps.min(45))
        } else {
            (base_scale, base_fps)
        }
    }

    /// Transitions mobile thermal state from `skin_temp_c` (°C) using deadband `hysteresis_c`
    /// around thresholds (`38 °C`, `42 °C`, `46 °C`) to prevent quality-budget oscillation.
    #[must_use]
    pub fn step_with_hysteresis(self, skin_temp_c: f32, hysteresis_c: f32) -> Self {
        if !skin_temp_c.is_finite() {
            return self;
        }
        let h = if hysteresis_c.is_finite() && hysteresis_c >= 0.0 {
            hysteresis_c
        } else {
            1.5
        };
        match self {
            Self::Nominal => {
                if skin_temp_c >= 46.0 {
                    Self::Critical
                } else if skin_temp_c >= 42.0 {
                    Self::Serious
                } else if skin_temp_c >= 38.0 {
                    Self::Fair
                } else {
                    Self::Nominal
                }
            }
            Self::Fair => {
                if skin_temp_c >= 46.0 {
                    Self::Critical
                } else if skin_temp_c >= 42.0 {
                    Self::Serious
                } else if skin_temp_c <= 38.0 - h {
                    Self::Nominal
                } else {
                    Self::Fair
                }
            }
            Self::Serious => {
                if skin_temp_c >= 46.0 {
                    Self::Critical
                } else if skin_temp_c <= 38.0 - h {
                    Self::Nominal
                } else if skin_temp_c <= 42.0 - h {
                    Self::Fair
                } else {
                    Self::Serious
                }
            }
            Self::Critical => {
                if skin_temp_c <= 38.0 - h {
                    Self::Nominal
                } else if skin_temp_c <= 42.0 - h {
                    Self::Fair
                } else if skin_temp_c <= 46.0 - h {
                    Self::Serious
                } else {
                    Self::Critical
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_thermal_budget_scales_resolution_and_framerate_monotonically() {
        let (s0, fps0) = MobileThermalState::Nominal.quality_budget();
        let (s1, fps1) = MobileThermalState::Fair.quality_budget();
        let (s2, fps2) = MobileThermalState::Serious.quality_budget();
        let (s3, fps3) = MobileThermalState::Critical.quality_budget();
        assert!(s0 > s1 && s1 > s2 && s2 > s3);
        assert!(fps0 >= fps1 && fps1 > fps2 && fps2 > fps3);

        let state = MobileThermalState::Nominal.step_with_hysteresis(38.5, 1.5);
        assert_eq!(state, MobileThermalState::Fair);
        assert_eq!(
            state.step_with_hysteresis(37.2, 1.5),
            MobileThermalState::Fair
        );
        assert_eq!(
            state.step_with_hysteresis(36.0, 1.5),
            MobileThermalState::Nominal
        );
        let (low_bat_scale, low_bat_fps) =
            MobileThermalState::Nominal.battery_aware_quality_budget(0.10, false);
        assert!(low_bat_scale < 1.0 && low_bat_fps == 30);
    }
}
