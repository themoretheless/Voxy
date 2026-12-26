//! Opt-in display isolation for unattended desktop checks. All geometry
//! checks happen while the new native window is still hidden.
use winit::{dpi::LogicalPosition, monitor::MonitorHandle, window::Window};

#[derive(Debug, PartialEq, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn contains(self, r: Self) -> bool {
        r.w > 0.
            && r.h > 0.
            && r.x >= self.x
            && r.y >= self.y
            && r.x + r.w <= self.x + self.w
            && r.y + r.h <= self.y + self.h
    }

    fn disjoint(self, r: Self) -> bool {
        self.x + self.w <= r.x
            || self.y + self.h <= r.y
            || r.x + r.w <= self.x
            || r.y + r.h <= self.y
    }

    fn center(self, w: f64, h: f64) -> Option<Self> {
        let r = Self {
            x: (self.x + (self.w - w) * 0.5).round(),
            y: (self.y + (self.h - h) * 0.5).round(),
            w,
            h,
        };
        self.contains(r).then_some(r)
    }

    fn display(monitor: &MonitorHandle) -> Self {
        let scale = coordinates(monitor.scale_factor());
        let p = monitor.position().to_logical::<f64>(scale);
        let s = monitor.size().to_logical::<f64>(scale);
        Self {
            x: p.x,
            y: p.y,
            w: s.width,
            h: s.height,
        }
    }

    fn window(window: &Window) -> Result<Self, String> {
        let scale = coordinates(window.scale_factor());
        let p = window
            .outer_position()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(scale);
        let s = window.outer_size().to_logical::<f64>(scale);
        Ok(Self {
            x: p.x,
            y: p.y,
            w: s.width,
            h: s.height,
        })
    }
}

// AppKit shares a logical desktop across Retina and non-Retina displays.
// On Windows and X11 the global desktop uses physical pixels.
fn coordinates(scale: f64) -> f64 {
    if cfg!(target_os = "macos") { scale } else { 1. }
}

fn enabled() -> Result<bool, String> {
    match std::env::var_os("VOXY_TEST_DISPLAY") {
        None => Ok(false),
        Some(value) if value == "secondary" => Ok(true),
        Some(_) => Err("VOXY_TEST_DISPLAY must be secondary when set".into()),
    }
}

/// Position a hidden QA window before creating its surface. Normal window
/// placement is unchanged when VOXY_TEST_DISPLAY is unset.
///
/// # Errors
/// Rejects unsupported placement or the absence of a separate display.
pub fn place_hidden(window: &Window) -> Result<(), String> {
    if !enabled()? {
        return Ok(());
    }
    if window.is_visible() == Some(true) || window.fullscreen().is_some() {
        return Err("test window must start hidden and windowed".into());
    }
    let main = window
        .primary_monitor()
        .ok_or("cannot identify primary display")?;
    let primary = Rect::display(&main);
    let frame = Rect::window(window)?;
    let target = window
        .available_monitors()
        .filter(|m| *m != main)
        .map(|m| Rect::display(&m))
        .filter(|screen| screen.disjoint(primary))
        .find_map(|screen| screen.center(frame.w, frame.h))
        .ok_or("no separate secondary display fits the hidden test window")?;
    if cfg!(target_os = "macos") {
        window.set_outer_position(LogicalPosition::new(target.x, target.y));
    } else {
        window.set_outer_position(winit::dpi::PhysicalPosition::new(target.x, target.y));
    }
    verify(window)
}

/// Verify both monitor identity and the entire outer rectangle. A monitor
/// reported by a window manager may contain only a fraction of a window.
///
/// # Errors
/// Hides a QA window and fails if it cannot stay off the main display.
pub fn verify(window: &Window) -> Result<(), String> {
    if !enabled()? {
        return Ok(());
    }
    let primary = window.primary_monitor().map(|m| Rect::display(&m));
    let actual = window.current_monitor().map(|m| Rect::display(&m));
    let frame = Rect::window(window);
    if let (Some(main), Some(screen), Ok(outer)) = (primary, actual, &frame)
        && main.disjoint(screen)
        && screen.contains(*outer)
        && main.disjoint(*outer)
    {
        return Ok(());
    }
    eprintln!("VOXY TEST DISPLAY rejected primary={primary:?} actual={actual:?} frame={frame:?}");
    window.set_visible(false);
    Err("unable to confirm that the entire test window is on a secondary display".into())
}

/// Recheck placement if the OS moves or rescales a running window.
///
/// # Errors
/// Fails on migration to the primary display or loss of monitor information.
pub fn on_event(window: &Window, event: &winit::event::WindowEvent) -> Result<(), String> {
    use winit::event::WindowEvent;
    if matches!(
        event,
        WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Occluded(false)
    ) {
        verify(window)?;
    }
    Ok(())
}

/// Show a window after final placement validation. Returns whether its caller
/// can explicitly request keyboard focus.
///
/// # Errors
/// Fails closed if the secondary display changed during startup.
pub fn show(window: &Window) -> Result<bool, String> {
    let isolated = enabled()?;
    if isolated {
        verify(window)?;
        let monitor = window
            .current_monitor()
            .ok_or("test display disconnected")?;
        eprintln!(
            "VOXY TEST DISPLAY secondary frame={:?} display={:?} refresh_mHz={:?}",
            Rect::window(window)?,
            Rect::display(&monitor),
            monitor.refresh_rate_millihertz()
        );
    }
    window.set_visible(true);
    if isolated {
        verify(window)?;
    }
    Ok(!isolated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entire_window_must_fit_including_on_a_negative_origin_display() {
        let left = Rect {
            x: -3200.,
            y: -471.,
            w: 3200.,
            h: 1800.,
        };
        let main = Rect {
            x: 0.,
            y: 0.,
            w: 2056.,
            h: 1329.,
        };
        let frame = left.center(1280., 828.).unwrap();
        assert!(left.contains(frame));
        assert!(main.disjoint(frame));
        assert!(left.disjoint(main));
        assert!(!left.contains(Rect { x: -1279., ..frame }));
        assert!(!main.disjoint(Rect { x: -1279., ..frame }));
        assert!(!main.disjoint(main));
        assert!(left.center(3201., 720.).is_none());
        assert!(left.center(1920., 1801.).is_none());
        assert!(left.center(0., 0.).is_none());
    }
}
