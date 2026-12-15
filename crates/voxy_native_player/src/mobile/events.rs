use super::{Instant, MobileGame, Vec2};
use voxy_player::desktop::KeyEdge;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::PhysicalKey,
    window::WindowId,
};

impl MobileGame {
    fn fail(&mut self, el: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        self.focus(false);
        #[cfg(feature = "mobile-qa")]
        if let Err(error) = self.record("failed") {
            eprintln!("Mobile diagnostics unavailable. {error}");
        }
        el.exit();
    }

    fn event(&mut self, el: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let input = self.focused && !self.playback();
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => el.exit(),
            WindowEvent::Focused(active) => self.focus(active),
            WindowEvent::Resized(new_size) => {
                let new = [new_size.width, new_size.height];
                if new == self.size {
                    return Ok(());
                }
                self.controls.resized(&mut self.session.runtime)?;
                self.size = new;
                self.hud = None;
                if let Some(gfx) = &mut self.graphics {
                    gfx.surface
                        .resize(new_size.width, new_size.height)
                        .map_err(|e| e.to_string())?;
                }
                self.last = Instant::now();
            }
            WindowEvent::RedrawRequested => self.frame()?,
            WindowEvent::Touch(t) if input => {
                let Some(hud) = self.hud else {
                    return Ok(());
                };
                let pixel = Vec2::new(t.location.x as f32, t.location.y as f32);
                let size = hud.size;
                let p = hud.logical(pixel);
                self.controls
                    .touch(&mut self.session.runtime, t.id, t.phase, p, size)?;
                #[cfg(feature = "mobile-qa")]
                if let Some(probe) = &mut self.probe {
                    probe.touch(
                        t.id,
                        t.phase,
                        (p / size).to_array(),
                        self.controls.ui,
                        self.controls.dispatched,
                    );
                }
            }
            WindowEvent::KeyboardInput { event, .. } if input => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == winit::keyboard::KeyCode::Escape
                        && event.state == ElementState::Pressed
                    {
                        el.exit();
                    } else {
                        let edge = KeyEdge {
                            code,
                            state: event.state,
                            repeat: event.repeat,
                            reverse: false,
                        };
                        // Keyboard releases may arrive while the next surface
                        // is being resized, before it has a visible HUD.
                        let size = self.hud.map_or_else(
                            || {
                                self.session
                                    .runtime
                                    .ui
                                    .snapshot()
                                    .map_or(Vec2::ONE, |s| Vec2::from_array(s.viewport))
                            },
                            |hud| hud.size,
                        );
                        self.controls.key(&mut self.session.runtime, edge, size)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl ApplicationHandler for MobileGame {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Err(error) = self.resume(el) {
            self.fail(el, error);
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.suspend();
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self
            .graphics
            .as_ref()
            .is_none_or(|gfx| id != gfx.window.id())
        {
            return;
        }
        if let Err(e) = self.event(el, event) {
            self.fail(el, e);
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(ControlFlow::Wait);
        if let Some(gfx) = &self.graphics
            && self.focused
            && !self.size.contains(&0)
        {
            if Instant::now() >= self.next {
                gfx.window.request_redraw();
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(self.next));
            }
        }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if self.error.is_none() {
            self.suspend();
        }
    }
}
