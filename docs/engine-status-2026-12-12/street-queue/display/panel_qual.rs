//! Minimal reproducible Metal presentation timing probe, independent of Street.
//! Run in voxy_app with the four combinations of --hdr and --float.
//! The timing pairs contain host seconds since initialization. A value
//! of 0 in presented is the drawable callback reporting a skipped frame.
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use voxy_render::DisplayTimestamps;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId, WindowLevel},
};
const N: u32 = 24;
struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    display: Option<DisplayTimestamps>,
    t: Instant,
    frames: Vec<[f64; 2]>,
}
impl Gpu {
    fn new(el: &ActiveEventLoop) -> Self {
        let option = |q: &str| std::env::args().any(|a| a == q);
        let w = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Voxy · Surface timing")
                    .with_window_level(if option("--float") {
                        WindowLevel::AlwaysOnTop
                    } else {
                        WindowLevel::Normal
                    })
                    .with_visible(false)
                    .with_resizable(false)
                    .with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080)),
            )
            .unwrap(),
        );
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(w.clone()).unwrap();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let mut config = surface.get_default_config(&adapter, 1920, 1080).unwrap();
        if option("--hdr") {
            config.format = wgpu::TextureFormat::Rgba16Float;
            config.color_space = wgpu::SurfaceColorSpace::ExtendedSrgbLinear;
        }

        config.present_mode = if option("--no-vsync") {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::Fifo
        };
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);
        w.set_visible(true);
        w.focus_window();
        w.request_redraw();
        let display = DisplayTimestamps::subscribe(&surface, N);
        Self {
            window: w,
            surface,
            device,
            queue,
            config,
            display,
            t: Instant::now(),
            frames: Vec::new(),
        }
    }
    fn draw(&mut self) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => panic!("surface unavailable"),
        };
        let t = self.t.elapsed().as_secs_f64();
        let view = frame.texture.create_view(&Default::default());
        let mut e = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let r = (self.frames.len() as f64 / 32.) * 0.25 + 0.018;
        e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("display timing"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r,
                        g: 0.05,
                        b: 0.09,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.queue.submit([e.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        self.frames.push([t, self.t.elapsed().as_secs_f64()]);
    }
}
#[derive(Default)]
struct App {
    gpu: Option<Gpu>,
    time: Option<Instant>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.gpu = Some(Gpu::new(el));
        self.time = Some(Instant::now() + Duration::from_millis(350));
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            el.exit();
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(g) = &mut self.gpu else {
            return;
        };
        if let Some(deadline) = self.time
            && deadline > Instant::now()
        {
            el.set_control_flow(ControlFlow::WaitUntil(deadline));
            return;
        }
        if g.frames.len() == N as usize {
            let Some(handle) = g.display.take() else {
                el.exit();
                return;
            };
            let data = handle.read(Duration::from_secs(2)).unwrap();
            println!(
                "{}",
                serde_json::json!({"format":format!("{:?}",g.config.format),"v":g.window.is_visible(),"f":g.window.has_focus(),"presented":data,"timing":g.frames})
            );
            el.exit();
            return;
        }
        g.draw();
        let pause = match g.frames.len() {
            1 => 410,
            2 => 1300,
            3 => 3100,
            4 => 410,
            21 => 1700,
            22 => 1200,
            23 => 380,
            24 => 250,
            _ => 18,
        };
        self.time = Some(Instant::now() + Duration::from_millis(pause));
        el.set_control_flow(ControlFlow::WaitUntil(self.time.unwrap()));
    }
}
fn main() {
    EventLoop::new()
        .unwrap()
        .run_app(&mut App::default())
        .unwrap();
}
