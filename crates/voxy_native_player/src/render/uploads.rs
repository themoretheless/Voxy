//! Uploads the models of prepared scenes on a thread of their own.
use super::{
    ModelKey, UploadedModel,
    models::{Origin, Residency},
    upload::upload_project_model,
};
use crate::loader::store::{IDLE_BYTES, Inputs, Recorder};
use crate::runtime::{SCENE_STACK_BYTES, Upcoming};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    thread::JoinHandle,
};
use voxy_assets::{AssetLocations, AssetSourceProvider};
use voxy_render::SceneRenderer;

pub(super) struct Uploaded {
    pub(super) key: ModelKey,
    pub(super) model: UploadedModel,
    pub(super) origin: Origin,
    pub(super) inputs: Inputs,
}

#[derive(Debug)]
pub(super) struct Uploader {
    pub(super) scene: String,
    /// Holds one model: the next waits until a frame has collected this one, so
    /// copies that no frame has submitted yet stay few.
    finished: Option<Receiver<Uploaded>>,
    cancelled: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Uploader {
    pub(super) fn spawn(
        upcoming: Arc<Upcoming>,
        keys: Vec<(ModelKey, Origin)>,
        provider: AssetSourceProvider,
        assets: AssetLocations,
        renderer: SceneRenderer,
        queue: wgpu::Queue,
    ) -> Option<Self> {
        let (sender, finished) = sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let scene = upcoming.scene.clone();
        let job = Job {
            upcoming,
            provider,
            assets,
            renderer,
            queue,
            sender,
            cancelled: cancelled.clone(),
        };
        let thread = std::thread::Builder::new()
            .name("model uploads".into())
            .stack_size(SCENE_STACK_BYTES)
            .spawn(move || job.run(keys))
            .ok()?;
        Some(Self {
            scene,
            finished: Some(finished),
            cancelled,
            thread: Some(thread),
        })
    }

    /// The next finished model, or whether more may come.
    pub(super) fn next(&self, wait: bool) -> Result<Uploaded, TryRecvError> {
        let finished = self.finished.as_ref().ok_or(TryRecvError::Disconnected)?;
        if wait {
            finished.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            finished.try_recv()
        }
    }

    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl Drop for Uploader {
    /// Never leave a thread using the device behind.
    fn drop(&mut self) {
        self.cancel();
        // It may be waiting for its last model to be collected.
        self.finished = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Job {
    upcoming: Arc<Upcoming>,
    provider: AssetSourceProvider,
    assets: AssetLocations,
    renderer: SceneRenderer,
    queue: wgpu::Queue,
    sender: SyncSender<Uploaded>,
    cancelled: Arc<AtomicBool>,
}

impl Job {
    /// An uncaught device error would panic, and memory pressure is no reason
    /// to push on. The scene uploads such a model itself, and reports why.
    fn upload(&self, key: &ModelKey) -> Option<(UploadedModel, Inputs)> {
        let device = self.renderer.device();
        let scopes = [
            wgpu::ErrorFilter::Validation,
            wgpu::ErrorFilter::OutOfMemory,
            wgpu::ErrorFilter::Internal,
        ]
        .map(|filter| device.push_error_scope(filter));
        let uploaded = Residency::upload(
            &self.provider,
            &self.assets,
            &self.upcoming.models,
            key,
            &self.renderer,
            &self.queue,
        );
        let mut clean = true;
        for scope in scopes.into_iter().rev() {
            clean &= pollster::block_on(scope.pop()).is_none();
        }
        uploaded.ok().filter(|_| clean)
    }

    fn run(self, keys: Vec<(ModelKey, Origin)>) {
        let mut bytes = 0;
        for (key, origin) in keys {
            if self.cancelled.load(Ordering::Relaxed) || bytes > IDLE_BYTES {
                return;
            }
            let Some((model, inputs)) = self.upload(&key) else {
                return;
            };
            bytes += model.resident_bytes();
            let uploaded = Uploaded {
                key,
                model,
                origin,
                inputs,
            };
            if self.sender.send(uploaded).is_err() {
                return;
            }
        }
    }
}

impl Residency {
    pub(super) fn upload(
        provider: &AssetSourceProvider,
        assets: &AssetLocations,
        models: &crate::loader::models::ModelResources,
        key: &ModelKey,
        renderer: &SceneRenderer,
        queue: &wgpu::Queue,
    ) -> Result<(UploadedModel, Inputs), String> {
        let source = Recorder::new(provider);
        let model = upload_project_model(
            &source,
            assets,
            models.get(&key.0),
            models.static_lod(&key.0),
            key,
            renderer,
            renderer.device(),
            queue,
        )?;
        Ok((model, source.finish()))
    }
}
