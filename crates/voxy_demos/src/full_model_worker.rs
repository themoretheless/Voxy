//! Bounded background preparation for the full secondary-motion example.
//! The render thread never waits for a physics result or builds a model mesh.
use crate::DemoError;
use crate::female_demo::FemaleDemo;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use voxy_render::SceneMesh;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub view: [f32; 3],
    pub paused: bool,
    pub pressing: bool,
    pub probe: bool,
    pub skin: bool,
    pub complexion: bool,
    pub strain: bool,
    pub hair: bool,
}
impl Controls {
    fn needs_publication(self, previous: Option<Self>, output: HairOutput) -> bool {
        if !self.paused {
            return true;
        }
        // Dedicated surfaces are in character space. A paused camera
        // change affects the render pass alone, including all LOD changes.
        let previous = previous.map(|mut p| {
            if output != HairOutput::Combined {
                p.view = self.view;
            }
            p
        });
        previous != Some(self)
    }

    pub fn capture(f: &FemaleDemo, paused: bool) -> Self {
        Self {
            view: [f.yaw, f.pitch, f.distance],
            paused,
            pressing: f.pressing,
            probe: f.probe_enabled,
            skin: f.show_skin,
            complexion: f.show_complexion,
            strain: f.show_strain,
            hair: f.show_hair,
        }
    }
}
#[derive(Debug)]
pub struct Frame {
    pub mesh: SceneMesh,
    pub body_indices: Vec<u32>,
    pub hair_indices: Vec<u32>,
    pub hair_frames: Option<Vec<voxy_render::FiberSurfaceFrame>>,
    /// Current-pose per-follower exposure/AO stream matching `hair_frames`
    /// (pose dependent; resident GPU hosts refresh `color.a` with it each tick).
    pub hair_exposure: Option<Vec<f32>>,
    pub hair_visible: bool,
    pub hair_transform: glam::Mat4,
    /// Rigid state of the eyes in the pose of `mesh`.
    pub eye_frame: crate::female_generated_eyes::EyeFrame,
    pub simulation_time: f64,
    pub title: String,
    pub work_ms: f64,
    pub phase_ms: [f64; 4],
    /// Accumulated solver costs; skin and hair run concurrently.
    pub solver_ms: [f64; 2],
}
impl Frame {
    fn validate_publication(&self) -> Result<(), DemoError> {
        if !self.simulation_time.is_finite()
            || self.simulation_time < 0.
            || !self.work_ms.is_finite()
            || self.work_ms < 0.
            || self.solver_ms.iter().any(|v| !v.is_finite() || *v < 0.)
            || self.phase_ms.iter().any(|v| !v.is_finite() || *v < 0.)
        {
            return Err("invalid full-model frame timing".into());
        }
        if let Some(frames) = &self.hair_frames
            && (frames.is_empty() || self.mesh.vertices().iter().any(|v| v.uv[0] == -7.))
        {
            return Err("invalid separated GPU hair publication".into());
        }
        if let Some(exposure) = &self.hair_exposure {
            let Some(frames) = &self.hair_frames else {
                return Err("GPU hair exposure without frames".into());
            };
            if exposure.len() != frames.len() * 60
                || exposure
                    .iter()
                    .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            {
                return Err("invalid separated GPU hair exposure publication".into());
            }
        } else if self.hair_frames.is_some() {
            return Err("separated GPU hair frames without exposure".into());
        }
        Ok(())
    }
}
/// Renderer-only payloads are private. The public worker constructor and
/// poll method retain their combined CPU / GPU scatter contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HairOutput {
    Combined,
    Scatter,
    Ribbons,
}

#[derive(Debug)]
pub(crate) struct PublishedGroom {
    pub mesh: Option<SceneMesh>,
    pub roots: voxy_render::SceneBounds,
    pub bounds: crate::female_hair::RibbonBounds,
    pub transform: glam::Mat4,
}

impl HairOutput {
    fn publish(
        self,
        simulation: &FemaleDemo,
        partition: &mut PartitionCache,
        started: std::time::Instant,
        advance_ms: f64,
        paused: bool,
    ) -> Result<Publication, DemoError> {
        let since = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.;
        let mesh_started = std::time::Instant::now();
        let (mesh, groom) = self
            .mesh(simulation)
            .map_err(|e| DemoError::from(e.to_string()))?;
        let mesh_ms = since(mesh_started);
        let partition_started = std::time::Instant::now();
        let (body_indices, hair_indices) = if self == Self::Combined {
            partition.partition(&mesh).map_err(|e| e.to_string())?
        } else {
            (mesh.indices().to_vec(), Vec::new())
        };
        let scatter = self == Self::Scatter;
        let hair_frames = scatter.then(|| simulation.gpu_hair_surface_frames());
        let hair_exposure = scatter.then(|| simulation.gpu_hair_surface_exposure());
        let partition_ms = since(partition_started);
        let streams_started = std::time::Instant::now();
        let mesh = mesh.with_prepared_upload_streams();
        let frame = Frame {
            mesh,
            body_indices,
            hair_indices,
            hair_frames,
            hair_exposure,
            hair_transform: simulation.gpu_hair_surface_transform(),
            eye_frame: simulation.eye_frame(),
            hair_visible: simulation.show_hair,
            simulation_time: simulation.simulation_time(),
            title: simulation.title(),
            work_ms: since(started),
            solver_ms: if paused {
                [0.; 2]
            } else {
                simulation.solver_ms
            },
            phase_ms: [advance_ms, mesh_ms, partition_ms, since(streams_started)],
        };
        Ok((frame, groom))
    }

    fn mesh(
        self,
        simulation: &FemaleDemo,
    ) -> Result<(SceneMesh, Option<PublishedGroom>), voxy_render::SceneError> {
        match self {
            Self::Ribbons => {
                // Keep one complete, immutable posed surface. The render
                // thread can change the camera and subset while paused, or
                // between publications, without consulting the solver.
                let (body, mesh, _) =
                    simulation.prepare_ribbons(glam::Mat4::IDENTITY, Default::default(), Ok)?;
                let groom = PublishedGroom {
                    roots: simulation.scalp_bounds(),
                    bounds: crate::female_hair::ribbon_bounds(&mesh),
                    transform: simulation.gpu_hair_surface_transform(),
                    mesh: Some(mesh),
                };
                Ok((body, Some(groom)))
            }
            Self::Scatter => Ok((simulation.mesh_without_hair()?, None)),
            Self::Combined => Ok((simulation.mesh()?, None)),
        }
    }
}

type Publication = (Frame, Option<PublishedGroom>);

#[derive(Debug)]
pub struct FullModelWorker {
    controls: Arc<Mutex<Controls>>,
    stopped: Arc<AtomicBool>,
    receiver: mpsc::Receiver<Result<Publication, DemoError>>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub title: String,
    pub failure: Option<String>,
}
impl FullModelWorker {
    pub fn new(
        simulation: FemaleDemo,
        controls: Controls,
        gpu_hair: bool,
        hair_solver: Option<crate::gpu_hair_solver::GpuHairLinearSolver>,
    ) -> std::io::Result<Self> {
        Self::for_scene(
            simulation,
            controls,
            if gpu_hair {
                HairOutput::Scatter
            } else {
                HairOutput::Combined
            },
            hair_solver,
        )
    }
    pub(crate) fn for_scene(
        mut simulation: FemaleDemo,
        controls: Controls,
        output: HairOutput,
        mut hair_solver: Option<crate::gpu_hair_solver::GpuHairLinearSolver>,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(controls));
        let stopped = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker_controls = shared.clone();
        let stop = stopped.clone();
        let title = simulation.title();
        let thread = std::thread::Builder::new()
            .name("voxy-full-model".into())
            .spawn(move || {
                let mut last = std::time::Instant::now();
                let mut previous = None;
                let mut partition = PartitionCache::default();
                while !stop.load(Ordering::Acquire) {
                    let settings = *worker_controls.lock().unwrap();
                    if !settings.needs_publication(previous, output) {
                        last = std::time::Instant::now();
                        std::thread::park_timeout(std::time::Duration::from_millis(4));
                        continue;
                    }
                    let started = std::time::Instant::now();
                    let elapsed = started.duration_since(last).as_secs_f64();
                    last = started;
                    [simulation.yaw, simulation.pitch, simulation.distance] = settings.view;
                    simulation.pressing = settings.pressing;
                    simulation.probe_enabled = settings.probe;
                    simulation.show_skin = settings.skin;
                    simulation.show_complexion = settings.complexion;
                    simulation.show_strain = settings.strain;
                    simulation.show_hair = settings.hair;
                    let advance_started = std::time::Instant::now();
                    let advance = if settings.paused {
                        Ok(())
                    } else {
                        match hair_solver.as_mut() {
                            Some(solver) => simulation.advance_with_hair_solver(elapsed, solver),
                            None => simulation.advance(elapsed),
                        }
                    };
                    let advance_ms = advance_started.elapsed().as_secs_f64() * 1000.;
                    let result = advance.map_err(DemoError::from).and_then(|()| {
                        output.publish(
                            &simulation,
                            &mut partition,
                            started,
                            advance_ms,
                            settings.paused,
                        )
                    });
                    previous = Some(settings);
                    let failed = result.is_err();
                    // One queued snapshot bounds memory; backpressure retains every solved state.
                    if sender.send(result).is_err() || failed {
                        break;
                    }
                }
            })?;
        Ok(Self {
            controls: shared,
            stopped,
            receiver,
            thread: Some(thread),
            title,
            failure: None,
        })
    }
    pub fn poll(&mut self, controls: Controls) -> Result<Option<Frame>, DemoError> {
        self.poll_scene(controls).map(|next| next.map(|p| p.0))
    }
    pub(crate) fn poll_scene(
        &mut self,
        controls: Controls,
    ) -> Result<Option<Publication>, DemoError> {
        *self.controls.lock().unwrap() = controls;
        if self.failure.is_some() {
            return Ok(None);
        }
        match self.receiver.try_recv() {
            Ok(Ok((frame, groom))) => {
                if let Err(error) = frame.validate_publication() {
                    return self.fail(error);
                }
                self.title.clone_from(&frame.title);
                Ok(Some((frame, groom)))
            }
            Ok(Err(error)) => self.fail(error),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => self.fail("full-model worker stopped".into()),
        }
    }
    fn fail(&mut self, error: DemoError) -> Result<Option<Publication>, DemoError> {
        self.title = format!("Physics preparation stopped | {error}");
        self.failure = Some(error.to_string());
        Err(error)
    }
}
impl Drop for FullModelWorker {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        // Release a producer blocked by its bounded output before joining it.
        let (_, empty) = mpsc::sync_channel(1);
        drop(std::mem::replace(&mut self.receiver, empty));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Hair/body index partition reused across frames while the mesh topology and the
/// per-vertex hair tags are unchanged, which holds for the whole run of one model.
#[derive(Default)]
struct PartitionCache {
    indices: Vec<u32>,
    hair_tags: Vec<bool>,
    body: Vec<u32>,
    hair: Vec<u32>,
}

impl PartitionCache {
    // The hair tag is an exact sentinel value, as in `partition_hair`.
    fn partition(&mut self, mesh: &SceneMesh) -> Result<(Vec<u32>, Vec<u32>), DemoError> {
        let tags: Vec<bool> = mesh.vertices().iter().map(|v| v.uv[0] == -7.).collect();
        if self.indices != mesh.indices() || self.hair_tags != tags {
            let (body, hair) = partition_hair(mesh)?;
            self.indices.clear();
            self.indices.extend_from_slice(mesh.indices());
            self.hair_tags = tags;
            self.body = body;
            self.hair = hair;
        }
        Ok((self.body.clone(), self.hair.clone()))
    }
}

pub fn partition_hair(mesh: &SceneMesh) -> Result<(Vec<u32>, Vec<u32>), DemoError> {
    let mut body = Vec::with_capacity(mesh.indices().len());
    let mut hair = Vec::new();
    for tri in mesh.indices().chunks_exact(3) {
        let n = tri
            .iter()
            .filter(|i| mesh.vertices()[**i as usize].uv[0] == -7.)
            .count();
        match n {
            0 => body.extend_from_slice(tri),
            3 => hair.extend_from_slice(tri),
            _ => return Err("mixed hair material triangle".into()),
        }
    }
    Ok((body, hair))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (
        FullModelWorker,
        mpsc::SyncSender<Result<Publication, DemoError>>,
        Controls,
    ) {
        let controls = Controls {
            view: [0., 0., 2.],
            paused: false,
            pressing: false,
            probe: false,
            skin: true,
            complexion: true,
            strain: false,
            hair: true,
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        (
            FullModelWorker {
                controls: Arc::new(Mutex::new(controls)),
                stopped: Arc::new(AtomicBool::new(false)),
                receiver,
                thread: None,
                title: "Initial pose".into(),
                failure: None,
            },
            sender,
            controls,
        )
    }

    #[test]
    fn paused_dedicated_groom_updates_only_on_model_changes() {
        let (_, _, mut controls) = fixture();
        controls.paused = true;
        let mut next = controls;
        next.view = [1., 0., 24.];
        for output in [HairOutput::Ribbons, HairOutput::Scatter] {
            assert!(next.needs_publication(None, output));
            assert!(!next.needs_publication(Some(controls), output));
            assert!(
                Controls {
                    hair: false,
                    ..next
                }
                .needs_publication(Some(controls), output)
            );
            assert!(
                Controls {
                    paused: false,
                    ..next
                }
                .needs_publication(Some(controls), output)
            );
        }
        assert!(next.needs_publication(Some(controls), HairOutput::Combined));
    }

    #[test]
    fn preparation_failure_emits_no_replacement_pose_and_reports_once() {
        let (mut worker, sender, controls) = fixture();
        sender
            .send(Ok((
                Frame {
                    mesh: SceneMesh::quad([1.; 4]),
                    body_indices: vec![0, 1, 2],
                    hair_indices: vec![],
                    hair_frames: None,
                    hair_exposure: None,
                    hair_visible: true,
                    hair_transform: glam::Mat4::IDENTITY,
                    eye_frame: crate::female_generated_eyes::EyeFrame::REST,
                    simulation_time: 0.,
                    title: "Valid pose".into(),
                    work_ms: 1.,
                    phase_ms: [0.; 4],
                    solver_ms: [0.; 2],
                },
                None,
            )))
            .unwrap();
        let retained = worker.poll(controls).unwrap().unwrap();
        assert_eq!(worker.title, "Valid pose");
        sender.send(Err("non-finite tissue state".into())).unwrap();
        assert_eq!(
            worker.poll(controls).unwrap_err(),
            "non-finite tissue state".into()
        );
        drop(sender);
        assert!(worker.poll(controls).unwrap().is_none());
        assert!(worker.poll(controls).unwrap().is_none());
        assert_eq!(worker.failure.as_deref(), Some("non-finite tissue state"));
        assert!(worker.title.contains("Physics preparation stopped"));
        assert_eq!(retained.title, "Valid pose");
        assert_eq!(retained.mesh.indices().len(), 6);
    }

    #[test]
    fn invalid_pose_metadata_is_rejected_before_publication() {
        let (mut worker, sender, controls) = fixture();
        sender
            .send(Ok((
                Frame {
                    mesh: SceneMesh::quad([1.; 4]),
                    body_indices: vec![0, 1, 2],
                    hair_indices: vec![],
                    hair_frames: None,
                    hair_exposure: None,
                    hair_visible: true,
                    hair_transform: glam::Mat4::IDENTITY,
                    eye_frame: crate::female_generated_eyes::EyeFrame::REST,
                    simulation_time: f64::NAN,
                    title: "Invalid replacement".into(),
                    work_ms: 1.,
                    phase_ms: [0.; 4],
                    solver_ms: [0.; 2],
                },
                None,
            )))
            .unwrap();
        assert_eq!(
            worker.poll(controls).unwrap_err(),
            "invalid full-model frame timing".into()
        );
        assert_ne!(worker.title, "Invalid replacement");
        assert!(worker.poll(controls).unwrap().is_none());
        assert!(worker.failure.is_some());
    }
    #[test]
    fn disconnected_worker_reports_once_and_keeps_diagnostic() {
        let (mut worker, sender, controls) = fixture();
        drop(sender);
        assert_eq!(
            worker.poll(controls).unwrap_err(),
            "full-model worker stopped".into()
        );
        let diagnostic = worker.title.clone();
        let mut camera_controls = controls;
        camera_controls.view[0] = 0.5;
        assert!(worker.poll(camera_controls).unwrap().is_none());
        assert_eq!(worker.title, diagnostic);
        assert_eq!(*worker.controls.lock().unwrap(), camera_controls);
    }
}
