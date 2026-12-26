use super::*;
use glam::Vec3;
use voxy_render::{
    CameraView, GraphicsBackend, GraphicsOptions, PresentPreference, RenderOutcome, Renderer,
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

const W: u32 = 1920;
const H: u32 = 1080;
const WARM: usize = 60;
const MIN_FRAMES: usize = 300;
const MAX_FRAMES: usize = 3600;
const LIMIT: u64 = 8_330_000;

struct Session {
    window: Arc<Window>,
    renderer: Renderer,
    frame: usize,
    start: Instant,
    last: Instant,
    intervals: Vec<u64>,
    events: Vec<Value>,
    peak_gpu: u64,
    before: Vec<u8>,
}
fn camera(renderer: &mut Renderer, frame: usize) -> Result<()> {
    // Frame zero and both inventory captures use the actual centre-pixel
    // edit ray, then tilt toward the horizon as the player travels.
    let cursor = route::CURSOR;
    let start = Vec3::new(
        cursor.voxel.x as f32,
        cursor.voxel.y as f32,
        cursor.voxel.z as f32,
    ) + Vec3::from_array(cursor.offset.map(|v| v as f32));
    let phase = frame.saturating_sub(WARM) as f32 * 0.017;
    let direction = Vec3::new(phase.sin() * 0.25, -1., (phase * 0.5).sin().abs() * 2.).normalize();
    renderer
        .update_camera(CameraView {
            eye: start,
            target: start + direction * 16.,
            up: Vec3::NEG_Z,
            ..Default::default()
        })
        .map_err(error)
}
fn upload(renderer: &mut Renderer, resident: &route::Resident, update: Update) -> Result<bool> {
    if let Update::Window(Some(packed)) = update {
        renderer
            .upload_prepared_lit_window(*packed, resident.center, None)
            .map_err(error)?;
        return Ok(true);
    }
    if let Update::Edited(changed) = update {
        let chunks: Vec<_> = changed
            .iter()
            .map(|&p| {
                let c = &resident.chunks[&p];
                (p, &c.mesh, &c.light)
            })
            .collect();
        if renderer
            .try_update_lit_chunks(&chunks, resident.center)
            .map_err(error)?
        {
            return Ok(false);
        }
    }
    let all: Vec<_> = resident
        .chunks
        .values()
        .map(|c| (c.pos, &c.mesh, &c.light))
        .collect();
    renderer
        .upload_lit_window(&all, resident.center, None)
        .map_err(error)?;
    Ok(true)
}
fn capture(renderer: &mut Renderer, out: &Path) -> Result<Vec<u8>> {
    camera(renderer, 0)?;
    let (w, h, data) = renderer.capture_world_rgba8(0).map_err(error)?;
    if (w, h) != (W, H) || data.len() != W as usize * H as usize * 4 {
        return Err("invalid terrain capture".into());
    }
    image::save_buffer(out, &data, w, h, image::ColorType::Rgba8).map_err(error)?;
    Ok(data)
}
impl Session {
    fn new(el: &ActiveEventLoop, route: &Route, out: &Path) -> Result<Self> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Voxy • Terrain streaming")
                    .with_inner_size(winit::dpi::PhysicalSize::new(W, H))
                    .with_resizable(false),
            )
            .map_err(error)?,
        );
        let mut renderer = pollster::block_on(Renderer::new_with_options(
            window.clone(),
            W,
            H,
            GraphicsOptions {
                backend: GraphicsBackend::Metal,
                present: PresentPreference::Immediate,
                ..Default::default()
            },
        ))
        .map_err(error)?;
        let info = renderer.adapter_info();
        if info.backend != wgpu::Backend::Metal
            || !matches!(
                info.device_type,
                wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
            )
        {
            return Err("physical Metal adapter required".into());
        }
        upload(&mut renderer, &route.resident, Update::Window(None))?;
        let peak_gpu = renderer.chunk_buffer_bytes();
        if peak_gpu > memory::GPU_LIMIT {
            return Err("GPU buffer limit exceeded".into());
        }
        let before = capture(&mut renderer, &out.join("before.png"))?;
        Ok(Self {
            window,
            renderer,
            before,
            peak_gpu,
            start: Instant::now(),
            last: Instant::now(),
            frame: 0,
            intervals: Vec::with_capacity(MAX_FRAMES),
            events: Vec::new(),
        })
    }
    fn step(&mut self, route: &mut Route) -> Result<bool> {
        if self.start.elapsed() > TIMEOUT || self.intervals.len() >= MAX_FRAMES {
            return Err("terrain route deadline exceeded".into());
        }
        if self.window.inner_size() != winit::dpi::PhysicalSize::new(W, H) {
            return Err("terrain window is not 1080p".into());
        }
        let event_start = route.events.len();
        let begin = Instant::now();
        let update = if self.frame >= WARM {
            route.advance()?
        } else {
            Update::None
        };
        let route_ns = begin.elapsed().as_nanos();
        let mut upload_data = Value::Null;
        if !matches!(update, Update::None) {
            let begin = Instant::now();
            let full = upload(&mut self.renderer, &route.resident, update)?;
            self.peak_gpu = self.peak_gpu.max(self.renderer.chunk_buffer_bytes());
            if self.peak_gpu > memory::GPU_LIMIT {
                return Err("GPU buffer limit exceeded".into());
            }
            upload_data = json!({"full":full,"bytes":self.renderer.chunk_upload_bytes(),"host_ns":begin.elapsed().as_nanos()});
        }
        camera(&mut self.renderer, self.frame)?;
        let outcome = self.renderer.render().map_err(error)?;
        if outcome != RenderOutcome::Presented {
            return Err(format!("incomplete presentation {outcome:?}"));
        }
        self.renderer
            .device()
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            })
            .map_err(error)?;
        let now = Instant::now();
        let ns = (now - self.last).as_nanos() as u64;
        if self.frame >= WARM {
            if event_start != route.events.len() {
                self.events.push(json!({
                    "index":self.intervals.len(),"event_start":event_start,
                    "event_end":route.events.len(),"route_ns":route_ns,
                    "upload":upload_data,"interval_ns":ns,
                    "acquire_ns":self.renderer.profile_acquire_time().as_nanos()
                }));
            }
            self.intervals.push(ns);
        }
        self.frame += 1;
        self.last = now;
        Ok(route.complete && self.intervals.len() >= MIN_FRAMES)
    }
    fn finish(&mut self, out: &Path) -> Result<Value> {
        let mut times = self.intervals.clone();
        times.sort_unstable();
        let n = times.len();
        let sum = times.iter().sum::<u64>();
        let p99 = times[(99 * n).div_ceil(100) - 1];
        let presented = self.renderer.profile_presented_frames();
        if presented != self.frame as u64 {
            return Err(format!("presented {presented} vs {}", self.frame));
        }
        let after = capture(&mut self.renderer, &out.join("after.png"))?;
        let changed = after
            .chunks_exact(4)
            .zip(self.before.chunks_exact(4))
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        if changed == 0 {
            return Err("excavation was not visible after return".into());
        }
        let passed = p99 <= LIMIT && sum <= LIMIT * n as u64;
        println!("Terrain p99 {p99} ns, changed {changed} pixels");
        Ok(json!({
            "adapter":self.renderer.adapter_info().name,"backend":"Metal","size":[W,H],
            "requested_present":"Immediate",
            "monitor_millihertz":self.window.current_monitor().and_then(|m|m.refresh_rate_millihertz()),
            "peak_gpu_chunk_buffers":self.peak_gpu,"changed_rgb_pixels":changed,
            "warmup":WARM,"presented":presented,"samples_ns":self.intervals,
            "events":self.events,"p99_ns":p99,"max_ns":times[n-1],
            "fps":1e9*n as f64/sum as f64,"limit_ns":LIMIT,"passed":passed
        }))
    }
}
struct App<'a> {
    route: &'a mut Route,
    out: &'a Path,
    scene: Option<Session>,
    result: Option<Result<Value>>,
}
impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.result.is_some() || el.exiting() {
            return;
        }
        if self.scene.is_some() {
            return;
        }
        match Session::new(el, self.route, self.out) {
            Ok(s) => self.scene = Some(s),
            Err(e) => {
                self.result = Some(Err(e));
                el.exit();
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if event == WindowEvent::CloseRequested {
            el.exit();
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // A final event-loop iteration after exit must not append the capture time.
        if self.result.is_some() || el.exiting() {
            return;
        }
        if let Some(session) = &mut self.scene {
            match session.step(self.route) {
                Ok(false) => (),
                Ok(true) => {
                    self.result = Some(session.finish(self.out));
                    el.exit();
                }
                Err(e) => {
                    self.result = Some(Err(e));
                    el.exit();
                }
            }
        }
    }
}
pub fn measure(route: &mut Route, out: &Path) -> Result<Value> {
    let el = EventLoop::new().map_err(error)?;
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        route,
        out,
        scene: None,
        result: None,
    };
    el.run_app(&mut app).map_err(error)?;
    app.result
        .unwrap_or_else(|| Err("window interrupted".into()))
}
