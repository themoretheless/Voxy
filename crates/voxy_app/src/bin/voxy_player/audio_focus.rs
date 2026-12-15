//! Native audio reconnection, callback watchdog and focus pause/resume.
use super::*;

impl WindowedPlayer {
    pub(super) fn retire_current_audio(&mut self, now: Instant) {
        let Some(mut worker) = self.audio_worker.take() else {
            return;
        };
        let connection = self.audio_conn.take();
        let until = if let Some(conn) = &connection {
            let capacity = conn.sender().capacity();
            if let Err(error) = conn.sender().fade_out(capacity) {
                eprintln!("voxy_player: audio fade-out skipped: {error}");
            }
            now + audio_fade_duration(conn.sample_rate(), capacity)
        } else {
            // An in-flight native open cannot be interrupted. Never join it on a frame.
            worker.close();
            now
        };
        self.retired_audio.push(RetiredAudio {
            worker,
            connection,
            until,
        });
    }

    pub(super) fn poll_retired_audio(&mut self, now: Instant) {
        self.retired_audio.retain_mut(|retired| {
            if now >= retired.until {
                retired.worker.close();
            }
            !retired.worker.is_finished()
        });
    }

    pub(super) fn set_audio_focus(&mut self, focused: bool) {
        self.audio_focused = focused;
        self.apply_audio_controls();
    }

    pub(super) fn apply_audio_controls(&mut self) {
        // Focus follows the advancing simulation, while P holds the queued
        // position. Both states survive an in-flight open or a device swap.
        // Repeated, unpaced frame measurements still mix and drain PCM, but
        // must not play a speeded-up soundtrack through the user's speakers.
        let muted = !self.audio_focused || self.profile.is_some();
        if let Some(conn) = &self.audio_conn {
            conn.sender().set_muted(muted);
            conn.sender().set_suspended(self.paused);
        }
        if muted || self.paused {
            for retired in &self.retired_audio {
                if let Some(conn) = &retired.connection {
                    conn.sender().set_muted(true);
                }
            }
        } else {
            self.runtime.audio_fade_in = 480;
        }
    }

    pub(super) fn poll_audio(&mut self) {
        let now = Instant::now();
        self.poll_retired_audio(now);
        if let Some(connection) = &self.audio_conn {
            if connection.stats().errors == 0 && connection.sender().is_connected() {
                if self
                    .audio_watchdog
                    .poll_callbacks(connection.callback_stats().callbacks, now)
                {
                    eprintln!("voxy_player: output callback stalled; scheduling reconnect");
                    self.retire_current_audio(now);
                    self.audio_reconnect_at = Some(now + std::time::Duration::from_secs(2));
                }
                return;
            }
            eprintln!("voxy_player: output device errors; scheduling reconnect");
            self.retire_current_audio(now);
            self.audio_reconnect_at = Some(now + std::time::Duration::from_secs(2));
        }
        if self.audio_worker.is_none() {
            let Some(after) = self.audio_reconnect_at else {
                return;
            };
            if now < after || self.retired_audio.len() >= 2 {
                return;
            }
            self.audio_worker = match OutputDeviceWorker::spawn_for_rate(16_384, AUDIO_RATE) {
                Ok(worker) => Some(worker),
                Err(error) => {
                    eprintln!("voxy_player: audio reconnect failed: {error}");
                    self.audio_reconnect_at = Some(now + std::time::Duration::from_secs(2));
                    return;
                }
            };
        }
        let Some(worker) = &mut self.audio_worker else {
            return;
        };
        match worker.poll() {
            Ok(Some(conn)) => {
                self.audio_conn = Some(conn);
                self.audio_reconnect_at = None;
                self.audio_watchdog.reset();
                self.apply_audio_controls();
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("voxy_player: audio device failed: {error}");
                self.retire_current_audio(now);
                self.audio_reconnect_at = Some(now + std::time::Duration::from_secs(2));
            }
        }
    }
}
