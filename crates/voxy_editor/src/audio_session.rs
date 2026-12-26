//! Owns playback preparation and the native audio device lifecycle.
use super::audio_play;
use std::time::Instant;

#[derive(Debug)]
struct RetiredDevice {
    worker: voxy_audio_device::OutputDeviceWorker,
    until: Instant,
    sender: Option<voxy_audio_device::OutputSender>,
    _frozen: Option<voxy_audio_device::FrozenOutputQueue>,
}

fn audio_fade_duration(sample_rate: u32, capacity: usize) -> std::time::Duration {
    let frames = u32::try_from(capacity).unwrap_or(u32::MAX);
    let millis = (u64::from(frames) * 1_000 / u64::from(sample_rate.max(1))) + 100;
    std::time::Duration::from_millis(millis)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum AudioOutputMode {
    Offline,
    Native,
}

#[derive(Debug)]
pub(super) struct AudioSession {
    play: Option<audio_play::AudioPlay>,
    output_mode: AudioOutputMode,
    device: Option<voxy_audio_device::OutputDeviceWorker>,
    connection: Option<voxy_audio_device::OutputConnection>,
    pending_play: Option<Instant>,
    // Optional window output could not open. Finish importing on the same
    // bounded worker at the logical mixer rate before retrying the device.
    preparing_offline: bool,
    preparation: Option<audio_play::AudioPreparation>,
    prepared: Option<audio_play::AudioPlay>,
    retired: Vec<std::thread::JoinHandle<()>>,
    checkpoint_requested: bool,
    native_checkpoint: Option<checkpoint::NativeCheckpoint>,
    checkpoint_startup: Option<checkpoint::OutputStartup>,
    failed_output: Option<voxy_audio_device::FrozenOutputQueue>,
    reconnect_after: Option<Instant>,
    watchdog: voxy_audio_device::CallbackWatchdog,
    retired_devices: Vec<RetiredDevice>,
    focused: bool,
}
impl Default for AudioSession {
    fn default() -> Self {
        Self {
            play: None,
            output_mode: AudioOutputMode::Offline,
            device: None,
            connection: None,
            pending_play: None,
            preparing_offline: false,
            preparation: None,
            prepared: None,
            retired: Vec::new(),
            checkpoint_requested: false,
            native_checkpoint: None,
            checkpoint_startup: None,
            failed_output: None,
            reconnect_after: None,
            watchdog: voxy_audio_device::CallbackWatchdog::default(),
            retired_devices: Vec::new(),
            focused: true,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
enum DevicePoll {
    Pending,
    Connected,
    Stopped,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum AudioPoll {
    Pending,
    Ready,
    RetryPlay,
}
#[allow(clippy::large_enum_variant)]
pub(super) enum AudioStart {
    Pending,
    Ready(Option<audio_play::AudioPlay>),
}
impl AudioSession {
    pub(super) fn set_focus(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(connection) = &self.connection {
            connection.sender().set_muted(!focused);
        }
        if !focused {
            for device in &self.retired_devices {
                if let Some(sender) = &device.sender {
                    sender.set_muted(true);
                }
            }
        }
    }

    /// Poll the owned device without changing the editor play state.
    fn poll_device(&mut self) -> Result<DevicePoll, Box<dyn std::error::Error>> {
        self.prune_retired_devices();
        if self.connection.is_none()
            && let Some(worker) = &mut self.device
        {
            match worker.poll() {
                Ok(Some(connection)) => {
                    connection.sender().set_muted(!self.focused);
                    self.connection = Some(connection);
                    self.watchdog.reset();
                    return Ok(DevicePoll::Connected);
                }
                Ok(None) => {
                    if worker.is_finished() {
                        worker.join()?;
                        self.device = None;
                        self.failed_output = None;
                        return Ok(DevicePoll::Stopped);
                    }
                }
                Err(error) => {
                    self.close_audio_device();
                    return Err(error.into());
                }
            }
        }
        Ok(DevicePoll::Pending)
    }

    pub(super) fn close_play_audio(&mut self) {
        self.reconnect_after = None;
        if self
            .play
            .as_ref()
            .is_some_and(|play| play.output_connection().is_some())
        {
            self.failed_output = None;
        }
        self.checkpoint_requested = false;
        self.native_checkpoint = None;
        self.checkpoint_startup = None;
        if let Some(audio) = self.play.take() {
            self.retired.extend(audio.close());
        }
    }
    pub(super) fn cancel_pending_audio(&mut self) {
        self.pending_play = None;
        self.preparing_offline = false;
        if let Some(audio) = self.prepared.take() {
            self.retired.extend(audio.close());
        }
        if let Some(preparation) = self.preparation.take() {
            self.retired.push(preparation.close());
        }
    }
    pub(super) fn close_audio_device(&mut self) {
        self.cancel_pending_audio();
        self.prune_retired_devices();
        let connection = self.connection.take();
        let Some(mut worker) = self.device.take() else {
            return;
        };
        let frozen = self.failed_output.take();
        let now = Instant::now();
        let until = if let Some(conn) = &connection
            && frozen.is_none()
        {
            let capacity = conn.sender().capacity();
            if let Err(error) = conn.sender().fade_out(capacity) {
                eprintln!("GAME AUDIO: fade-out skipped: {error}");
            }
            now + audio_fade_duration(conn.sample_rate(), capacity)
        } else {
            worker.close();
            now
        };
        self.retired_devices.push(RetiredDevice {
            worker,
            until,
            sender: connection.map(|conn| conn.sender().clone()),
            _frozen: frozen,
        });
    }

    fn prune_retired_devices(&mut self) {
        let now = Instant::now();
        self.retired_devices.retain_mut(|retired| {
            if now >= retired.until {
                retired.worker.close();
            }
            !retired.worker.is_finished()
        });
    }
    fn poll_failed_output(&mut self, stalled: bool) -> Result<(), Box<dyn std::error::Error>> {
        if self.checkpoint_requested {
            return Ok(());
        }
        let Some(play) = &mut self.play else {
            return Ok(());
        };
        let Some(connection) = play.output_connection() else {
            return Ok(());
        };
        if self.failed_output.is_none()
            && (stalled || connection.stats().errors != 0 || !connection.sender().is_connected())
        {
            self.failed_output = Some(connection.sender().freeze_for_recovery()?);
        }
        let Some(frozen) = &mut self.failed_output else {
            return Ok(());
        };
        if play.poll_offline_transition(frozen)? {
            self.output_mode = AudioOutputMode::Offline;
            // Keep the old queue frozen until its stream worker has stopped.
            self.close_audio_device();
            self.reconnect_after = Some(Instant::now());
            eprintln!("GAME AUDIO: native stream failed; mixer continued offline");
        }
        Ok(())
    }

    fn defer_reconnect(&mut self, error: impl std::fmt::Display) {
        self.close_audio_device();
        self.reconnect_after = Some(Instant::now() + std::time::Duration::from_secs(2));
        eprintln!("GAME AUDIO: reconnect deferred: {error}");
    }

    fn poll_reconnect(&mut self) {
        let Some(after) = self.reconnect_after else {
            return;
        };
        if self.checkpoint_requested || self.pending_play.is_some() {
            return;
        }
        if let Err(error) = self.poll_device() {
            self.defer_reconnect(error);
            return;
        }
        if Instant::now() < after {
            return;
        }
        if self.device.is_none() {
            if self.retired_devices.len() >= 2 {
                return;
            }
            let Some(play) = self.play.as_ref() else {
                self.reconnect_after = None;
                return;
            };
            match voxy_audio_device::OutputDeviceWorker::spawn_for_rate(4096, play.sample_rate()) {
                Ok(worker) => self.device = Some(worker),
                Err(error) => self.defer_reconnect(error),
            }
            return;
        }
        let (Some(connection), Some(play)) = (&self.connection, &mut self.play) else {
            return;
        };
        let owned = self
            .device
            .as_ref()
            .is_some_and(|worker| worker.owns_connection(connection));
        let errors = connection.stats().errors;
        if !owned || connection.sample_rate() != play.sample_rate() || errors != 0 {
            let message = format!(
                "replacement stream at {} Hz cannot continue {} Hz playback (active={owned}, errors={errors})",
                connection.sample_rate(),
                play.sample_rate()
            );
            self.defer_reconnect(message);
            return;
        }
        // Do not commit the offline prefix to a replacement before its first
        // callback. The watchdog retries a silent open that never starts.
        if connection.callback_stats().callbacks == 0 {
            return;
        }
        match play.poll_native_transition(connection) {
            Ok(true) => {
                self.output_mode = AudioOutputMode::Native;
                self.reconnect_after = None;
                eprintln!(
                    "GAME AUDIO: mixer {} Hz reconnected to native output {} Hz",
                    connection.sample_rate(),
                    connection.device_sample_rate()
                );
            }
            Ok(false) => {}
            Err(error) => self.defer_reconnect(error),
        }
    }

    fn poll_preparation(
        &mut self,
        scene: &voxy_scene::SceneGraph,
        project: &super::prefab_authoring::AuthoringProject,
    ) -> Result<AudioPoll, Box<dyn std::error::Error>> {
        if self.retired.iter().any(|worker| !worker.is_finished()) {
            return Ok(AudioPoll::Pending);
        }
        for worker in self.retired.drain(..) {
            worker.join().map_err(|_| "audio import worker panicked")?;
        }
        if let Some(preparation) = &self.preparation
            && !preparation.matches(scene)?
        {
            if let Some(preparation) = self.preparation.take() {
                self.retired.push(preparation.close());
            }
            return Ok(AudioPoll::Pending);
        }
        if self.preparation.is_none() {
            let rate = match &self.connection {
                Some(connection) => connection.sample_rate(),
                None if self.preparing_offline => voxy_audio_device::DEFAULT_MIXER_RATE,
                None => return Err("missing audio connection".into()),
            };
            self.preparation = Some(audio_play::AudioPreparation::new(scene, project, rate)?);
        }
        if self
            .preparation
            .as_mut()
            .ok_or("missing audio preparation")?
            .poll()?
        {
            let preparation = self
                .preparation
                .take()
                .ok_or("missing ready audio preparation")?;
            if self.preparing_offline != self.connection.is_none() {
                return Err("audio output changed during preparation".into());
            }
            self.prepared = Some(preparation.finish(self.connection.clone(), project)?);
            self.pending_play = None;
            return Ok(AudioPoll::Ready);
        }
        Ok(AudioPoll::Pending)
    }

    pub(super) fn play(&self) -> Option<&audio_play::AudioPlay> {
        self.play.as_ref()
    }
    pub(super) fn play_mut(&mut self) -> Option<&mut audio_play::AudioPlay> {
        self.play.as_mut()
    }
    pub(super) fn set_play(&mut self, play: Option<audio_play::AudioPlay>) {
        self.play = play;
    }
    #[cfg(test)]
    pub(crate) fn inject_stream_failure(&mut self) {
        let connection = self.play.as_ref().unwrap().output_connection().unwrap();
        self.failed_output = Some(connection.sender().freeze_queue().unwrap());
    }

    #[cfg(test)]
    pub(crate) fn set_reconnect_deadline(&mut self, deadline: Instant) {
        assert!(self.reconnecting_offline());
        self.reconnect_after = Some(deadline);
    }

    pub(crate) fn reconnect_after_restore(&mut self) {
        // The restored mixer is already live. A rejected candidate must
        // never start a worker or change the original session's retry state.
        if self.output_mode == AudioOutputMode::Offline
            && self
                .play
                .as_ref()
                .is_some_and(|p| p.output_connection().is_none())
            && self.device.is_none()
            && self.reconnect_after.is_none()
        {
            self.reconnect_after = Some(Instant::now());
        }
    }

    pub(crate) fn reconnecting_offline(&self) -> bool {
        self.reconnect_after.is_some()
            && self.output_mode == AudioOutputMode::Offline
            && self.native_checkpoint.is_none()
            && self.checkpoint_startup.is_none()
            && self
                .play
                .as_ref()
                .is_some_and(|play| play.output_connection().is_none())
    }
    pub(crate) fn output_mode(&self) -> AudioOutputMode {
        self.output_mode
    }
    pub(super) fn set_output_mode(&mut self, mode: AudioOutputMode) {
        self.output_mode = mode;
    }
    pub(super) fn is_pending(&self) -> bool {
        self.pending_play.is_some()
    }
    pub(super) fn request_play(&mut self) {
        self.pending_play = Some(Instant::now());
    }
    pub(super) fn poll(
        &mut self,
        scene: &voxy_scene::SceneGraph,
        project: &super::prefab_authoring::AuthoringProject,
    ) -> Result<AudioPoll, Box<dyn std::error::Error>> {
        if self
            .pending_play
            .is_some_and(|started| started.elapsed() > std::time::Duration::from_mins(3))
        {
            self.close_audio_device();
            return Err("audio preparation timed out".into());
        }
        if self.checkpoint_requested || self.native_checkpoint.is_some() {
            self.watchdog.reset();
            return Ok(AudioPoll::Pending);
        }
        let stalled = self.connection.as_ref().is_some_and(|connection| {
            self.watchdog
                .poll_callbacks(connection.callback_stats().callbacks, Instant::now())
        });
        if stalled
            && self
                .play
                .as_ref()
                .and_then(audio_play::AudioPlay::output_connection)
                .is_none()
        {
            if self.reconnect_after.is_some() {
                self.defer_reconnect("replacement output callback stalled");
            } else {
                let pending = self.is_pending();
                self.close_audio_device();
                if pending {
                    return Err("audio output callback stalled during preparation".into());
                }
            }
        }
        self.poll_failed_output(stalled)?;
        if self.reconnect_after.is_some() {
            self.poll_reconnect();
            return Ok(AudioPoll::Pending);
        }
        let optional_start = self.is_pending()
            && self.device.is_some()
            && self.connection.is_none()
            && self.output_mode == AudioOutputMode::Offline;
        let device = match self.poll_device() {
            Err(error) if optional_start => {
                // No stream or PCM queue has been published yet. Only an
                // optional device open may fall back, never an import error.
                self.close_audio_device();
                self.preparing_offline = true;
                self.request_play();
                eprintln!("GAME AUDIO: starting mixer offline, output unavailable: {error}");
                DevicePoll::Pending
            }
            result => result?,
        };
        if !self.preparing_offline
            && (device == DevicePoll::Stopped
                || (self.device.is_none() && self.retired_devices.len() < 2))
            && self.pending_play.take().is_some()
        {
            return Ok(AudioPoll::RetryPlay);
        }
        if (self.connection.is_some() || self.preparing_offline) && self.is_pending() {
            let result = self.poll_preparation(scene, project);
            if result.is_err() {
                self.close_audio_device();
            }
            return result;
        }
        Ok(AudioPoll::Pending)
    }
    pub(super) fn prepare_start(
        &mut self,
        scene: &voxy_scene::SceneGraph,
        project: &super::prefab_authoring::AuthoringProject,
        has_window: bool,
    ) -> Result<AudioStart, Box<dyn std::error::Error>> {
        let native = (self.output_mode == AudioOutputMode::Native || has_window)
            && scene
                .components::<voxy_gameplay::AudioSource>()
                .next()
                .is_some();
        if native && self.preparing_offline {
            if self.output_mode == AudioOutputMode::Native {
                self.cancel_pending_audio();
                return Err("native output required during offline audio preparation".into());
            }
            let Some(play) = self.prepared.take() else {
                return Ok(AudioStart::Pending);
            };
            self.preparing_offline = false;
            self.reconnect_after = Some(Instant::now() + std::time::Duration::from_secs(2));
            return Ok(AudioStart::Ready(Some(play)));
        }
        if native && self.connection.is_none() {
            voxy_gameplay::extract_scene_audio(scene, 128)?;
            if self.device.is_none() {
                self.prune_retired_devices();
                if self.retired_devices.len() >= 2 {
                    self.request_play();
                    return Ok(AudioStart::Pending);
                }
                self.device = Some(voxy_audio_device::OutputDeviceWorker::spawn_for_rate(
                    4096,
                    voxy_audio_device::DEFAULT_MIXER_RATE,
                )?);
            }
            self.request_play();
            return Ok(AudioStart::Pending);
        }
        if native {
            if self.prepared.is_none() {
                self.request_play();
                return Ok(AudioStart::Pending);
            }
            Ok(AudioStart::Ready(self.prepared.take()))
        } else {
            self.close_audio_device();
            if !has_window {
                for worker in self.retired.drain(..) {
                    worker.join().map_err(|_| "audio worker panicked")?;
                }
            }
            Ok(AudioStart::Ready(audio_play::AudioPlay::prepare(
                scene, project, None,
            )?))
        }
    }
    /// Transfer already-closed old playback workers to the host's retirement owner.
    pub(crate) fn take_retired_workers(&mut self) -> Vec<std::thread::JoinHandle<()>> {
        std::mem::take(&mut self.retired)
    }
    pub(super) fn join_workers(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        for mut retired in self.retired_devices.drain(..) {
            if let Err(error) = retired.worker.join() {
                errors.push(format!("retired audio device: {error}"));
            }
        }
        if let Some(mut worker) = self.device.take()
            && let Err(error) = worker.join()
        {
            errors.push(format!("audio device worker: {error}"));
        }
        for worker in self.retired.drain(..) {
            if let Err(payload) = worker.join() {
                errors.push(format!(
                    "audio worker panicked: {}",
                    super::panic_message(payload.as_ref())
                ));
            }
        }
        errors
    }
    #[cfg(test)]
    pub(super) fn inject_preparation(&mut self, preparation: audio_play::AudioPreparation) {
        self.preparation = Some(preparation);
        self.request_play();
    }
    #[cfg(test)]
    pub(super) fn has_preparation(&self) -> bool {
        self.preparation.is_some()
    }
    #[cfg(test)]
    pub(super) fn has_retired_workers(&self) -> bool {
        !self.retired.is_empty()
    }
}

#[path = "audio_session_checkpoint.rs"]
pub(crate) mod checkpoint;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_audio_fade_deadline_covers_the_queued_ramp() {
        assert_eq!(
            audio_fade_duration(48_000, 0),
            std::time::Duration::from_millis(100)
        );
        assert_eq!(
            audio_fade_duration(48_000, 48_000),
            std::time::Duration::from_millis(1_100)
        );
        assert!(audio_fade_duration(44_100, 16_384) > std::time::Duration::from_millis(470));
    }
}
