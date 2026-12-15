//! Host prerequisites checked only when opening an interactive window.
use winit::event_loop::EventLoop;

/// Creates the desktop event loop with winit's default backend selection.
///
/// # Errors
/// Returns an actionable diagnostic before winit dereferences a missing keyboard
/// library, or the native window system's event-loop creation error.
pub fn event_loop() -> Result<EventLoop<()>, String> {
    #[cfg(target_os = "linux")]
    {
        let present = |key| std::env::var(key).is_ok_and(|value| !value.is_empty());
        let wayland = present("WAYLAND_DISPLAY") || present("WAYLAND_SOCKET");
        let x11 = present("DISPLAY") && !wayland;
        if (wayland || x11)
            && (xkbcommon_dl::xkbcommon_option().is_none()
                || xkbcommon_dl::xkbcommon_compose_option().is_none())
        {
            return Err("Keyboard support is missing. Install libxkbcommon (libxkbcommon0 on Debian) to open a window.".into());
        }
        if x11 && xkbcommon_dl::x11::xkbcommon_x11_option().is_none() {
            return Err("X11 keyboard support is missing. Install libxkbcommon-x11 (libxkbcommon-x11-0 on Debian) to open a window.".into());
        }
    }
    #[cfg(target_os = "macos")]
    if std::env::var_os("VOXY_TEST_DISPLAY").is_some()
        || std::env::var_os("VOXY_UNATTENDED_WINDOW").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        return EventLoop::builder()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .build()
            .map_err(|error| error.to_string());
    }
    EventLoop::new().map_err(|error| error.to_string())
}
