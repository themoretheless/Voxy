//! Window redraw pacing for the profile stress paths.
//!
//! Explicit non-vsync presentation (`--present-mode immediate`, or `mailbox` where the
//! driver offers it) only removes the swapchain display-sync block; the winit run loop
//! must also be driven with `Poll` so redraws do not wait for the next display refresh or
//! compositor wakeup. The default/FIFO path keeps `Wait`.

use super::*;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ControlFlow;
use winit::window::{Window, WindowAttributes};

/// `--window-monitor <name|refresh:MHZ|size:WxH>`: place the stress window on a secondary
/// monitor (matched against the monitor name, or by refresh/size when winit reports a
/// generic name) instead of the main display. None when absent (default unchanged).
pub(crate) fn window_monitor_from_args() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--window-monitor" {
            return args.next().filter(|name| !name.is_empty());
        }
    }
    None
}

/// Window/graphics mode flags parsed from the command line and environment.
pub(crate) struct WindowModes {
    pub bodycam: bool,
    pub clean_cam: bool,
    pub camcorder: bool,
    pub far_photoreal_fast: bool,
}

/// Parses the presentation-mode flags before the window is created.
pub(crate) fn parse_window_modes() -> WindowModes {
    let camcorder = std::env::args()
        .any(|arg| matches!(arg.as_str(), "--camcorder" | "--videocam" | "--video"))
        || std::env::var("VOXY_CAMCORDER").is_ok_and(|value| value == "1");
    let clean_cam = !camcorder
        && (crate::animals::check_requested()
            || std::env::args().any(|arg| matches!(arg.as_str(), "--cam" | "--clean-cam"))
            || std::env::var("VOXY_CAM").is_ok_and(|value| value == "1"));
    let bodycam = camcorder
        || clean_cam
        || std::env::args().any(|arg| matches!(arg.as_str(), "--bodycam" | "--photoreal"))
        || std::env::var("VOXY_BODYCAM").is_ok_and(|value| value == "1");
    let far_photoreal_fast = std::env::args().any(|arg| arg == "--far-photoreal-fast");
    WindowModes {
        bodycam,
        clean_cam,
        camcorder,
        far_photoreal_fast,
    }
}

/// Default window attributes for the stress/profile window (hidden until the scene is
/// ready; 1920x1080 non-resizable in profile mode).
pub(crate) fn window_attributes(profile: bool, title: String) -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(title)
        .with_visible(false)
        .with_inner_size(winit::dpi::LogicalSize::new(1280, 720));
    if profile {
        attributes
            .with_inner_size(PhysicalSize::new(1920, 1080))
            .with_resizable(false)
    } else {
        attributes
    }
}

/// Moves the still-hidden window onto the requested secondary monitor by probing winit
/// screen positions until `current_monitor()` reports the target refresh/size/name. winit's
/// window position coordinate space relative to multiple/mixed-scale displays is not
/// directly exposed, so this avoids guessing the conversion and never shows the window on
/// the main display before the move succeeds.
pub(crate) fn place_window_on_monitor(
    window: &Window,
    event_loop: &ActiveEventLoop,
    wanted: &str,
    target_size: PhysicalSize<u32>,
) -> Option<String> {
    let target = event_loop.available_monitors().find(|monitor| {
        if let Some(rest) = wanted.strip_prefix("refresh:") {
            return rest
                .parse::<u32>()
                .ok()
                .is_some_and(|hz| monitor.refresh_rate_millihertz() == Some(hz * 1000));
        }
        if let Some(rest) = wanted.strip_prefix("size:") {
            return rest
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
                .is_some_and(|(w, h)| monitor.size().width == w && monitor.size().height == h);
        }
        monitor.name().is_some_and(|name| name.contains(wanted))
    })?;
    let wanted_name = target.name();
    let wanted_refresh = target.refresh_rate_millihertz();
    let wanted_size = target.size();
    let monitor_pos = target.position();
    let mut xs = vec![
        monitor_pos.x,
        monitor_pos.x - 3200,
        monitor_pos.x - 1600,
        -3200,
        -1600,
        0,
        480,
        960,
        1440,
        1920,
        2400,
        3200,
        3840,
    ];
    xs.sort_unstable();
    xs.dedup();
    let mut ys: Vec<i32> = (-6000..=8000).step_by(200).collect();
    ys.extend([monitor_pos.y, 0, 1080, 1329, 2160, 2658, 3198, 3489]);
    ys.sort_unstable();
    ys.dedup();
    // Probe a coarse grid around every display configuration; the hidden window is only
    // shown after a match, so the main screen never displays the stress window.
    for &x in &xs {
        for &y in &ys {
            window.set_outer_position(PhysicalPosition::new(x, y));
            if let Some(current) = window.current_monitor() {
                let name_match = current.name() == wanted_name;
                let refresh_match =
                    wanted_refresh.is_some() && current.refresh_rate_millihertz() == wanted_refresh;
                let size_match = current.size().width == wanted_size.width
                    && current.size().height == wanted_size.height;
                if name_match || refresh_match || size_match {
                    // The hidden window was created at the main display's scale; restore the
                    // requested physical stress size on this monitor and centre it there.
                    let _ = window.request_inner_size(target_size);
                    if let Ok(before) = window.outer_position() {
                        let dx = monitor_pos.x
                            + (wanted_size.width.saturating_sub(target_size.width) / 2) as i32
                            - before.x;
                        let dy = monitor_pos.y
                            + (wanted_size.height.saturating_sub(target_size.height) / 2) as i32
                            - before.y;
                        window.set_outer_position(PhysicalPosition::new(x + dx, y + dy));
                    }
                    let current = window.current_monitor().or(Some(current));
                    eprintln!(
                        "Voxy stress window moved off main display to monitor={:?} refresh_mhz={:?} at winit ({x}, {y}) outer={:?} inner={:?}",
                        current
                            .as_ref()
                            .and_then(winit::monitor::MonitorHandle::name),
                        current
                            .as_ref()
                            .and_then(winit::monitor::MonitorHandle::refresh_rate_millihertz),
                        window.outer_position().ok(),
                        window.inner_size()
                    );
                    return current.and_then(|monitor| monitor.name());
                }
            }
        }
    }
    eprintln!(
        "Voxy window monitor {wanted:?} could not be reached; window remains on the default display"
    );
    None
}

impl VoxyApp {
    /// Applies `--window-monitor` to the hidden window right after creation.
    pub(crate) fn place_window_on_monitor_if_requested(
        &self,
        window: &Window,
        event_loop: &ActiveEventLoop,
    ) {
        let Some(wanted) = window_monitor_from_args() else {
            return;
        };
        let target_size = if self.profile.is_some() {
            PhysicalSize::new(1920, 1080)
        } else {
            PhysicalSize::new(1280, 720)
        };
        let _ = place_window_on_monitor(window, event_loop, &wanted, target_size);
    }

    /// Records current display/window placement before the profile report is written.
    pub(crate) fn record_profile_display(&self) {
        if let (Some(profile), Some(window)) = (&self.profile, &self.window) {
            record_display_info(profile, window.as_ref());
        }
    }
}

/// Records the actual monitor name/refresh and window placement in the profile report.
pub(crate) fn record_display_info(profile: &frame_profile::Profile, window: &Window) {
    let Some(monitor) = window.current_monitor() else {
        return;
    };
    let position = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(0, 0));
    let size = window.inner_size();
    eprintln!(
        "Voxy display: monitor={:?} refresh_mhz={:?} position=({}, {}) inner_size={}x{} scale={}",
        monitor.name(),
        monitor.refresh_rate_millihertz(),
        position.x,
        position.y,
        size.width,
        size.height,
        window.scale_factor()
    );
    profile.set_display_info(frame_profile::DisplayInfo {
        monitor: monitor.name().unwrap_or_else(|| "unknown".to_owned()),
        refresh_mhz: monitor.refresh_rate_millihertz().unwrap_or(0),
        window_position: [position.x, position.y],
        window_size: [size.width, size.height],
    });
}

impl VoxyApp {
    pub(crate) fn drive_presentation(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self
            .surface_retry_at
            .filter(|deadline| *deadline > Instant::now())
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            return;
        }
        let uncapped = self.graphics.present.mode().is_some()
            && self.renderer.as_ref().is_some_and(|renderer| {
                matches!(
                    renderer.configured_present_mode(),
                    wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox
                )
            });
        event_loop.set_control_flow(if uncapped {
            ControlFlow::Poll
        } else {
            ControlFlow::Wait
        });
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
