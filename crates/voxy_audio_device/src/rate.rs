//! Native callback state. Queue frames keep the mixer/checkpoint rate. Only
//! already-consumed samples and a rational sub-frame phase belong to the device.
use crossbeam_queue::ArrayQueue;

#[derive(Debug)]
pub(crate) struct RateAdapter {
    input: u64,
    output: u64,
    credit: u64,
    previous: [f32; 2],
    current: [f32; 2],
    sum: [f32; 2],
    remaining: u64,
}

impl RateAdapter {
    pub(crate) fn new(input: u32, output: u32) -> Result<Self, &'static str> {
        if input == 0 || output == 0 || input > output.saturating_mul(32) {
            return Err("invalid or unsupported output sample rate ratio");
        }
        Ok(Self {
            input: input.into(),
            output: output.into(),
            credit: 0,
            previous: [0.; 2],
            current: [0.; 2],
            sum: [0.; 2],
            remaining: input.into(),
        })
    }

    pub(crate) fn reset(&mut self) {
        self.credit = 0;
        self.previous = [0.; 2];
        self.current = [0.; 2];
        self.sum = [0.; 2];
        self.remaining = self.input;
    }

    pub(crate) fn next(&mut self, frames: &ArrayQueue<[f32; 2]>) -> Option<[f32; 2]> {
        if self.input == self.output {
            return frames.pop();
        }
        if self.input < self.output {
            // Causal linear interpolation, with one input frame of history.
            if self.credit < self.input {
                let sample = frames.pop()?;
                self.previous = self.current;
                self.current = sample;
                self.credit += self.output;
            }
            self.credit -= self.input;
            let fraction = self.credit as f32 / self.output as f32;
            return Some(std::array::from_fn(|i| {
                self.previous[i] * fraction + self.current[i] * (1. - fraction)
            }));
        }

        // Integrate the source over each device frame. Retain a partial interval
        // on underrun. The admitted rate ratio bounds work to at most 33 reads.
        while self.remaining != 0 {
            if self.credit == 0 {
                self.current = frames.pop()?;
                self.credit = self.output;
            }
            let duration = self.remaining.min(self.credit);
            for (sum, value) in self.sum.iter_mut().zip(self.current) {
                *sum += value * duration as f32;
            }
            self.remaining -= duration;
            self.credit -= duration;
        }
        let frame = self
            .sum
            .map(|value| (value / self.input as f32).clamp(-1., 1.));
        self.sum = [0.; 2];
        self.remaining = self.input;
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::output_queue;

    #[test]
    fn one_second_preserves_time_pitch_and_stereo_across_callback_splits() {
        for input in [44_100_u32, 48_000, 96_000] {
            for output in [44_100_u32, 48_000, 96_000] {
                let (sender, receiver) = output_queue(input as usize).unwrap();
                let mut adapter = RateAdapter::new(input, output).unwrap();
                for i in 0..input {
                    let value = (std::f64::consts::TAU * 440. * f64::from(i) / f64::from(input))
                        .sin() as f32;
                    sender.submit([value, -value]).unwrap();
                }
                let mut rendered = vec![0.; 2 * output as usize];
                for block in rendered.chunks_mut(254) {
                    assert_eq!(
                        receiver.render_at_rate(block, &mut adapter),
                        ((block.len() / 2) as u64, 0)
                    );
                }
                let cycles = rendered
                    .chunks_exact(2)
                    .map(|stereo| {
                        assert_eq!(stereo[0], -stereo[1]);
                        stereo[0]
                    })
                    .collect::<Vec<_>>()
                    .windows(2)
                    .filter(|w| w[0] <= 0. && w[1] > 0.)
                    .count();
                assert!(
                    (439..=440).contains(&cycles),
                    "{input} to {output}: {cycles}"
                );
                assert!(receiver.recv().is_err());
                assert_eq!(adapter.credit, 0);
            }
        }
    }

    #[test]
    fn focus_drains_pause_holds_and_freeze_does_not_change_phase() {
        let (sender, receiver) = output_queue(4).unwrap();
        let mut rate = RateAdapter::new(48_000, 96_000).unwrap();
        assert_eq!(sender.submit_frames(&[[0.5; 2], [1.; 2]]).submitted, 2);
        sender.set_muted(true);
        let mut frame = [1.; 2];
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (1, 0));
        assert_eq!(frame, [0.; 2]);
        sender.set_suspended(true);
        sender.set_muted(false);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (0, 0));
        assert_eq!(frame, [0.; 2]);
        let mut frozen = sender.freeze_queue().unwrap();
        sender.set_suspended(false);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (0, 0));
        let mut checkpoint = frozen.checkpoint(4).unwrap().unwrap();
        assert_eq!(checkpoint.frames, [[1_f32.to_bits(); 2]]);
        checkpoint.frames[0] = [0; 2];
        frozen
            .replace(&checkpoint.prepare(4).unwrap())
            .unwrap()
            .unwrap();
        drop(frozen);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (1, 0));
        assert_eq!(frame, [0.; 2], "no prior PCM across publication");
    }

    #[test]
    fn pause_and_focus_are_independent_and_can_change_before_first_callback() {
        let (sender, receiver) = output_queue(4).unwrap();
        let mut rate = RateAdapter::new(48_000, 48_000).unwrap();
        sender.set_muted(true);
        sender.set_suspended(true);
        sender.submit([0.25; 2]).unwrap();
        sender.submit([0.75; 2]).unwrap();
        let mut frame = [1.; 2];
        sender.set_muted(false);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (0, 0));
        assert_eq!(frame, [0.; 2]);
        sender.set_muted(true);
        sender.set_suspended(false);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (1, 0));
        assert_eq!(frame, [0.; 2]);
        sender.set_muted(false);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (1, 0));
        assert_eq!(frame, [0.75; 2]);
        sender.set_muted(true);
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (0, 0));
        assert_eq!(frame, [0.; 2]);
    }

    #[test]
    fn tiny_queue_and_underrun_preserve_partial_downsample_interval() {
        assert!(RateAdapter::new(0, 48_000).is_err());
        assert!(RateAdapter::new(48_000, 0).is_err());
        assert!(RateAdapter::new(48_000, 1).is_err());
        let (sender, receiver) = output_queue(1).unwrap();
        let mut rate = RateAdapter::new(96_000, 48_000).unwrap();
        let mut frame = [1.; 2];
        sender.submit([0.25; 2]).unwrap();
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (0, 1));
        assert_eq!(frame, [0.; 2]);
        sender.submit([0.75; 2]).unwrap();
        assert_eq!(receiver.render_at_rate(&mut frame, &mut rate), (1, 0));
        assert_eq!(frame, [0.5; 2]);
    }
}
