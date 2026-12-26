use crate::AudioMixer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

/// Audio engine wrapping `AudioMixer` + optional live `cpal` output stream.
/// Stays completely silent and safe in headless tests or when no output device exists.
pub struct AudioEngine {
    pub mixer: Arc<Mutex<AudioMixer>>,
    _stream: Option<cpal::Stream>,
}

impl std::fmt::Debug for AudioEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioEngine")
            .field("output_active", &self._stream.is_some())
            .finish()
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new_headless()
    }
}

impl AudioEngine {
    pub fn new_headless() -> Self {
        Self {
            mixer: Arc::new(Mutex::new(AudioMixer::new(44_100))),
            _stream: None,
        }
    }

    pub fn try_start_output(&mut self) -> Result<(), String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| "no default audio output device".to_string())?;
        let config = device
            .default_output_config()
            .map_err(|e| format!("failed to query audio config: {e}"))?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!(
                "unsupported audio sample format: {:?}",
                config.sample_format()
            ));
        }
        let channels = config.channels() as usize;
        let sample_rate = config.sample_rate().0;
        if let Ok(mut m) = self.mixer.lock() {
            m.output_rate = sample_rate.max(8_000);
        }
        let mixer = Arc::clone(&self.mixer);
        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| {
                    if let Ok(mut m) = mixer.try_lock() {
                        if channels == 2 {
                            m.render_stereo(data);
                        } else if channels >= 1 {
                            let frames = data.len() / channels;
                            let mut stereo = vec![0.0f32; frames * 2];
                            m.render_stereo(&mut stereo);
                            for f in 0..frames {
                                let mono = 0.5 * (stereo[f * 2] + stereo[f * 2 + 1]);
                                for c in 0..channels {
                                    data[f * channels + c] = mono;
                                }
                            }
                        }
                    } else {
                        data.fill(0.0);
                    }
                },
                |_| {},
                None,
            )
            .map_err(|e| format!("failed to build output stream: {e}"))?;
        stream
            .play()
            .map_err(|e| format!("failed to start audio stream: {e}"))?;
        self._stream = Some(stream);
        Ok(())
    }
}
