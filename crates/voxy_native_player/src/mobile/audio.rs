use std::time::{Duration, Instant};
use voxy_audio_device::{OutputConnection, OutputDeviceWorker};

/// A closing worker still owns its stream. Never start another one until it exits.
#[derive(Default)]
pub(super) struct Output {
    worker: Option<OutputDeviceWorker>,
    connection: Option<OutputConnection>,
    closing: bool,
    retry: Option<Instant>,
}

impl Output {
    pub(super) fn stop(&mut self) {
        self.connection = None;
        if let Some(worker) = self.worker.as_mut() {
            worker.close();
            self.closing = true;
        }
    }

    pub(super) fn update(&mut self, now: Instant) -> Option<&OutputConnection> {
        if self.closing {
            if self.worker.as_ref().is_some_and(|w| !w.is_finished()) {
                return None;
            }
            self.worker = None;
            self.closing = false;
        }
        if self.retry.is_some_and(|at| now < at) {
            return None;
        }
        if let Err(error) = self.open() {
            eprintln!("Mobile audio unavailable. {error}");
            self.stop();
            self.retry = Some(now + Duration::from_secs(2));
            return None;
        }
        self.connection.as_ref()
    }

    fn open(&mut self) -> Result<(), String> {
        if self.worker.is_none() {
            self.worker = Some(OutputDeviceWorker::spawn_for_rate(
                8192,
                crate::runtime::AUDIO_RATE,
            )?);
        }
        let worker = self.worker.as_mut().ok_or("audio worker unavailable")?;
        if self.connection.is_none() {
            self.connection = worker.poll()?;
        }
        if worker.is_finished()
            || self
                .connection
                .as_ref()
                .is_some_and(|c| c.stats().errors != 0)
        {
            return Err("audio stream stopped".into());
        }
        Ok(())
    }
}
