//! Native touch player for a self-contained game. A suspend drops every
//! surface reference while retaining the simulation and an atomic resume slot.
mod audio;
mod controls;
mod events;
mod hud;
#[cfg(feature = "mobile-qa")]
mod qa;
mod save;

use crate::render::{Notice, StandaloneGraphics};
use glam::Vec2;
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use voxy_render::{RenderOutcome, SceneSurface};
use winit::{
    event_loop::{ActiveEventLoop, EventLoop},
    window::Window,
};

pub const PACKAGE_LIMIT: usize = voxy_assets::PROJECT_PACKAGE_LIMITS.max_document_bytes;
#[cfg(feature = "mobile-qa")]
pub use voxy_player::replay::{MAX_BYTES as REPLAY_LIMIT, Replay};

struct Graphics {
    game: StandaloneGraphics,
    surface: SceneSurface,
    window: Arc<Window>,
}

pub struct MobileGame {
    session: save::Session,
    graphics: Option<Graphics>,
    size: [u32; 2],
    hud: Option<hud::Layout>,
    controls: controls::Controls,
    output: audio::Output,
    last: Instant,
    next: Instant,
    focused: bool,
    presented: bool,
    error: Option<String>,
    #[cfg(feature = "mobile-qa")]
    probe: Option<qa::Probe>,
}

impl std::fmt::Debug for MobileGame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MobileGame")
            .field("tick", &self.session.runtime.ticks)
            .field("size", &self.size)
            .field("focused", &self.focused)
            .field("presented", &self.presented)
            .finish_non_exhaustive()
    }
}

// A logical HUD scales with density while preserving enough room for
// authored labels. World and surface resolution stay in physical pixels.
fn hud_scale(size: [u32; 2], density: f32) -> f32 {
    density
        .min(size[0] as f32 / 720.0)
        .min(size[1] as f32 / 480.0)
        .max(1.0)
}

impl MobileGame {
    /// # Errors
    /// Reject an invalid archive or unavailable private save location.
    pub fn open(bytes: &[u8], data: &Path) -> Result<Self, String> {
        Ok(Self::new(save::Session::start(bytes, Some(data))?))
    }

    #[cfg(feature = "mobile-qa")]
    /// # Errors
    /// Reject an invalid archive or test tape. Recorded input never consumes live saves.
    pub fn open_qa(
        bytes: &[u8],
        data: &Path,
        replay: Option<Replay>,
        watch: Option<Replay>,
    ) -> Result<Self, String> {
        if replay.is_some() && watch.is_some() {
            return Err("live diagnostics cannot include a scripted run".into());
        }
        let mut game = Self::new(save::Session::start(
            bytes,
            replay.is_none().then_some(data),
        )?);
        game.probe = Some(qa::Probe::new(data.to_owned(), replay, watch)?);
        Ok(game)
    }

    fn new(session: save::Session) -> Self {
        if let Some(tick) = session.restored {
            eprintln!("Resumed game at tick {tick}");
        }
        let now = Instant::now();
        Self {
            session,
            graphics: None,
            size: [0; 2],
            hud: None,
            controls: controls::Controls::default(),
            output: audio::Output::default(),
            last: now,
            next: now,
            focused: false,
            presented: false,
            error: None,
            #[cfg(feature = "mobile-qa")]
            probe: None,
        }
    }

    /// # Errors
    /// Propagates device, event loop and simulation failures.
    pub fn run(mut self, event_loop: EventLoop<()>) -> Result<(), String> {
        event_loop.run_app(&mut self).map_err(|e| e.to_string())?;
        self.error.map_or(Ok(()), Err)
    }

    fn resume(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        if self.graphics.is_some() {
            return Ok(());
        }
        let window = Arc::new(
            el.create_window(Window::default_attributes())
                .map_err(|e| e.to_string())?,
        );
        let size = window.inner_size();
        self.size = [size.width, size.height];
        self.hud = None;
        let mut surface = pollster::block_on(SceneSurface::new(
            Arc::clone(&window),
            size.width.max(1),
            size.height.max(1),
        ))
        .map_err(|e| e.to_string())?;
        if let Err(e) = surface.enable_msaa4() {
            eprintln!("MSAA unavailable. {e}");
        }
        let game = StandaloneGraphics::build(
            surface.device(),
            surface.queue(),
            surface.create_scene_renderer(),
            &self.session.runtime,
        )?;
        window.set_visible(true);
        window.request_redraw();
        self.graphics = Some(Graphics {
            game,
            surface,
            window,
        });
        self.focus(true);
        self.presented = false;
        #[cfg(feature = "mobile-qa")]
        if let Some(probe) = &mut self.probe {
            probe.starts += 1;
            probe.on_resume = probe.observe(&self.session.runtime)?;
            self.record("resumed")?;
        }
        Ok(())
    }

    fn suspend(&mut self) {
        if self.graphics.take().is_none() {
            return;
        }
        self.focus(false);
        if self.error.is_some() {
            // A failed frame must not overwrite the previous durable slot.
            self.presented = false;
            return;
        }
        if self.presented {
            self.session.suspend();
        }
        self.presented = false;
        #[cfg(feature = "mobile-qa")]
        if let Err(e) = self.record("suspended") {
            self.error = Some(e);
        }
    }

    fn playback(&self) -> bool {
        #[cfg(feature = "mobile-qa")]
        if self.probe.as_ref().is_some_and(|p| p.tape.is_some()) {
            return true;
        }
        false
    }

    fn focus(&mut self, value: bool) {
        self.focused = value;
        self.last = Instant::now();
        self.next = self.last;
        self.session.runtime.set_focused(value);
        if !value {
            self.controls = controls::Controls::default();
            self.output.stop();
        }
    }

    fn frame(&mut self) -> Result<(), String> {
        if self.size.contains(&0) || self.graphics.is_none() || !self.focused {
            return Ok(());
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64().min(0.1);
        self.last = now;
        let playback = self.playback();
        let Some(gfx) = &mut self.graphics else {
            return Ok(());
        };
        let runtime = &mut self.session.runtime;
        let hud = hud::Layout::for_window(self.size, &gfx.window);
        if self.hud.is_some_and(|last| last != hud) {
            self.controls.resized(runtime)?;
            self.hud = None;
        }
        let viewport = hud.size;
        gfx.game.ui_viewport = Some(viewport);
        gfx.game.ui_matrix = hud.transform;
        #[cfg(feature = "mobile-qa")]
        if let Some(p) = &mut self.probe
            && let Some(tape) = &p.tape
            && p.samples.is_empty()
        {
            p.samples = tape.run(runtime)?;
        }
        if playback {
            runtime
                .ui
                .refresh(&runtime.project.loaded.graph, viewport.to_array())
                .map_err(|e| e.to_string())?;
        } else {
            let steps = runtime.advance(dt, viewport, self.output.update(now))?;
            if steps > 0 {
                self.controls.after_step(runtime)?;
            }
        }
        let notice = self.session.save_failed.then_some(Notice {
            failed: true,
            message: "Resume save unavailable",
        });
        gfx.game
            .set_notice(notice, &gfx.surface, runtime, self.size);
        let (result, _, _) = gfx
            .game
            .present(&mut gfx.surface, runtime, self.size, None)?;
        self.next = match result {
            RenderOutcome::Presented => {
                self.hud = Some(hud);
                self.presented = true;
                #[cfg(feature = "mobile-qa")]
                if let Some(p) = &mut self.probe {
                    p.frames += 1;
                    if p.frames <= 3 || p.frames.is_multiple_of(15) || p.input_pending {
                        p.input_pending = false;
                        self.record("presented")?;
                    }
                }
                now + Duration::from_secs_f64(1.0 / 60.0)
            }
            RenderOutcome::SkippedValidation => return Err("frame validation failed".to_owned()),
            _ => Instant::now() + Duration::from_millis(50),
        };
        Ok(())
    }
}
#[cfg(test)]
mod tests;
