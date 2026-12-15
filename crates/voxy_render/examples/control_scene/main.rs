//! Windowed, completion-gated 1080p control scene. See docs/engine-status-2026-12-12/eng05-control.md.
mod geometry;
mod measurement;
mod offscreen;
mod scene;
mod verify;
use glam::{Mat4, Vec3};
use scene::{Mode, Scene};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use voxy_render::*;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const W: u32 = 1920;
const H: u32 = 1080;
const LIGHT: Vec3 = Vec3::new(-3.2, 6.4, 4.2);
const WARM: usize = 60;
const SAMPLES: usize = 300;
const LIMIT_NS: u64 = 8_330_000;
fn lod_error(err: LodError) -> Box<dyn std::error::Error> {
    format!("LOD {err:?}").into()
}
fn p99(values: &[u64]) -> u64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[(sorted.len() * 99).div_ceil(100) - 1]
}

struct Run {
    window: Arc<Window>,
    host: SceneSurface,
    scene: Scene,
    report: serde_json::Value,
    frame: usize,
    last: Option<Instant>,
    samples: Vec<u64>,
    stages: [Vec<u64>; 5],
    gpu: Option<FrameTimestampBatch>,
    display: Option<DisplayTimestamps>,
}
impl Run {
    fn start(el: &ActiveEventLoop) -> Result<Self> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Voxy • 3D control")
                    .with_resizable(false)
                    .with_inner_size(winit::dpi::PhysicalSize::new(W, H)),
            )?,
        );
        let mut host = pollster::block_on(SceneSurface::new_with_timestamps(window.clone(), W, H))?;
        let mode = host.enable_unthrottled_presentation()?;
        let adapter = host.adapter().get_info();
        if adapter.backend != wgpu::Backend::Metal
            || !matches!(
                adapter.device_type,
                wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
            )
        {
            return Err("physical Metal GPU required".into());
        }
        let report = serde_json::json!({
            "adapter":adapter.name,"backend":"Metal","mode":format!("{mode:?}"),
            "format":format!("{:?}",host.color_format()),"size":[W,H],
            "monitor_millihertz":window.current_monitor().and_then(|m|m.refresh_rate_millihertz()),
            "qualified":false,"release":!cfg!(debug_assertions)
        });
        let scene = pollster::block_on(Scene::new(&host))?;
        let gpu = FrameTimestampBatch::new(host.device(), host.queue(), SAMPLES as u32)?;
        Ok(Self {
            window,
            host,
            scene,
            report,
            frame: 0,
            last: None,
            samples: Vec::with_capacity(SAMPLES),
            stages: std::array::from_fn(|_| Vec::with_capacity(SAMPLES)),
            gpu: Some(gpu),
            display: None,
        })
    }
    fn step(&mut self, out: &Path) -> Result<bool> {
        if self.window.inner_size() != winit::dpi::PhysicalSize::new(W, H) {
            return Err("window is not 1920x1080".into());
        }
        if self.frame == 0 {
            self.report["pixels"] = verify::run(&mut self.host, &mut self.scene, out)?;
        }
        if self.frame + 1 == WARM {
            self.display = self.host.trace_display((SAMPLES + 1) as u32);
        }
        let timing = self
            .frame
            .checked_sub(WARM)
            .and_then(|index| self.gpu.as_ref()?.frame(index as u32));
        let phase = (self.frame as f32 - WARM as f32) * std::f32::consts::TAU / SAMPLES as f32;
        let counts = self
            .scene
            .present(&mut self.host, phase, Mode::Full, false, timing)?;
        if !verify::counts_ok(counts) {
            return Err(format!(
                "invalid frame {}: {}",
                self.frame,
                serde_json::to_string(&counts)?
            )
            .into());
        }
        let now = Instant::now();
        if self.frame >= WARM {
            let delta = now.duration_since(self.last.ok_or("missing warmup")?);
            let ns = u64::try_from(delta.as_nanos())?;
            self.samples.push(ns);
            for (times, value) in self.stages.iter_mut().zip(self.scene.stage_ns) {
                times.push(value);
            }
            self.stages[4].push(ns - self.scene.stage_ns.iter().sum::<u64>());
        }
        self.last = Some(now);
        self.frame += 1;
        if self.samples.len() != SAMPLES {
            return Ok(false);
        }
        self.finish(out)?;
        Ok(true)
    }

    fn finish(&mut self, out: &Path) -> Result<()> {
        let p = p99(&self.samples);
        let elapsed = self.samples.iter().sum::<u64>();
        self.report["timing"] = serde_json::json!({
            "interval":"completed frame to completed frame, including event loop, acquire, updates, submit, present, device poll",
            "warmup":WARM,"samples_ns":self.samples,"p99_ns":p,"max_ns":self.samples.iter().max(),
            "limit_ns":LIMIT_NS,"mean_fps":SAMPLES as f64*1e9/elapsed as f64
        });
        for (name, values) in [
            "acquire_and_setup",
            "encode",
            "submit_and_present",
            "wait_after_present",
            "event_loop_and_validation",
        ]
        .into_iter()
        .zip(&mut self.stages)
        {
            values.sort_unstable();
            self.report["host_stage_ns"][name] = serde_json::json!({"p50":values[SAMPLES/2-1],"p99":p99(values),"max":values[SAMPLES-1]});
        }
        let gpu = self.gpu.take().ok_or("missing GPU batch")?.read_ms()?;
        let display = self
            .display
            .take()
            .map(|stream| stream.read(Duration::from_secs(3)))
            .transpose()?;
        let clocks = measurement::summarize(&gpu, display.as_deref());
        let passed = clocks["passed"] == true
            && !cfg!(debug_assertions)
            && self.report["pixels"]["passed"] == true
            && p <= LIMIT_NS
            && elapsed <= LIMIT_NS * SAMPLES as u64;
        self.report["clocks"] = clocks;
        self.report["qualified"] = passed.into();
        std::fs::write(
            out.join("report.json"),
            serde_json::to_vec_pretty(&self.report)?,
        )?;
        println!("3D control p99={p}ns qualified={passed}");
        if !passed {
            return Err("control scene unqualified, see report.json".into());
        }
        Ok(())
    }
}

struct App {
    run: Option<Run>,
    out: PathBuf,
    done: Option<Result<()>>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.done.is_some() || el.exiting() {
            return;
        }
        if self.run.is_none() {
            match Run::start(el) {
                Ok(r) => self.run = Some(r),
                Err(e) => {
                    self.done = Some(Err(e));
                    el.exit();
                }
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
        if self.done.is_some() || el.exiting() {
            return;
        }
        if let Some(run) = &mut self.run {
            match run.step(&self.out) {
                Ok(false) => (),
                Ok(true) => {
                    self.done = Some(Ok(()));
                    el.exit();
                }
                Err(e) => {
                    self.done = Some(Err(e));
                    el.exit();
                }
            }
        }
    }
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("expected NEW_OUTPUT_DIRECTORY")?);
    let diagnostic = match args.next() {
        None => false,
        Some(flag) if flag == "--offscreen" && args.next().is_none() => true,
        _ => return Err("unexpected argument".into()),
    };
    std::fs::create_dir(&out)?;
    if diagnostic {
        return pollster::block_on(offscreen::run(&out));
    }
    let mut app = App {
        run: None,
        out,
        done: None,
    };
    let el = EventLoop::new()?;
    el.set_control_flow(ControlFlow::Poll);
    el.run_app(&mut app)?;
    app.done
        .unwrap_or_else(|| Err("control interrupted".into()))
}

#[test]
fn nearest_rank_keeps_tail() {
    let mut v = vec![1; 300];
    v[..3].fill(10);
    assert_eq!(p99(&v), 1);
    v[3] = 10;
    assert_eq!(p99(&v), 10);
}
