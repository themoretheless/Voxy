//! Keep a separate start/end pair for every frame. Metal can execute the
//! resolve blit before fragment timestamps are available in the same command
//! buffer. Wait once after the final frame, then resolve all pairs together.
use std::time::Duration;

const STRIDE: u64 = 2 * wgpu::QUERY_SIZE as u64;
const FRAMES_PER_SET: u32 = wgpu::QUERY_SET_MAX_QUERIES / 2;
const _: () =
    assert!((STRIDE * FRAMES_PER_SET as u64).is_multiple_of(wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT));
const MAX_FRAMES: u32 = 36_000;

#[derive(Debug)]
pub struct FrameTimestampBatch {
    device: wgpu::Device,
    queue: wgpu::Queue,
    queries: Vec<wgpu::QuerySet>,
    results: wgpu::Buffer,
    count: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct FrameTimestamps<'a> {
    query_set: &'a wgpu::QuerySet,
    start_index: u32,
    started: bool,
}

impl FrameTimestampBatch {
    /// Allocate once for a bounded run. The adapter must support pass timestamps.
    /// # Errors
    /// Rejects unsupported devices, invalid periods and excessive storage.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, count: u32) -> Result<Self, String> {
        let size = STRIDE * u64::from(count);
        if !(1..=MAX_FRAMES).contains(&count) || size > device.limits().max_buffer_size {
            return Err("invalid GPU frame timestamp count".into());
        }
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
            || !queue.get_timestamp_period().is_finite()
            || queue.get_timestamp_period() <= 0.
        {
            return Err("GPU pass timestamps unavailable".into());
        }
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            queries: (0..count)
                .step_by(FRAMES_PER_SET as usize)
                .map(|first| {
                    device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("frame start and end"),
                        ty: wgpu::QueryType::Timestamp,
                        count: 2 * (count - first).min(FRAMES_PER_SET),
                    })
                })
                .collect(),
            results: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame timestamp pairs"),
                size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            count,
        })
    }

    /// Increment the index only after successful submission. A lost or
    /// occluded surface can retry the same frame without losing a sample.
    #[must_use]
    pub fn frame(&self, index: u32) -> Option<FrameTimestamps<'_>> {
        (index < self.count).then(|| FrameTimestamps {
            query_set: &self.queries[(index / FRAMES_PER_SET) as usize],
            start_index: 2 * (index % FRAMES_PER_SET),
            started: false,
        })
    }

    /// Resolve all submitted samples in milliseconds after the measured loop.
    /// # Errors
    /// Rejects missing, unordered or inaccessible timestamps instead of
    /// discarding slow or invalid samples.
    pub fn read_ms(self) -> Result<Vec<f64>, String> {
        let size = self.results.size();
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timestamps readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| e.to_string())?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut first = 0;
        for queries in &self.queries {
            let frames = (self.count - first).min(FRAMES_PER_SET);
            encoder.resolve_query_set(
                queries,
                0..2 * frames,
                &self.results,
                u64::from(first) * STRIDE,
            );
            first += frames;
        }
        encoder.copy_buffer_to_buffer(&self.results, 0, &buffer, 0, size);
        let submission = self.queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |status| {
            let _ = send.send(status);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| e.to_string())?;
        receive
            .recv_timeout(Duration::from_secs(1))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let bytes = slice.get_mapped_range().map_err(|e| e.to_string())?;
        let result = decode(&bytes, self.queue.get_timestamp_period());
        drop(bytes);
        buffer.unmap();
        result
    }
}

fn decode(bytes: &[u8], period_ns: f32) -> Result<Vec<f64>, String> {
    let chunks = bytes.chunks_exact(STRIDE as usize);
    if bytes.is_empty()
        || !chunks.remainder().is_empty()
        || !period_ns.is_finite()
        || period_ns <= 0.
    {
        return Err("invalid GPU timestamp data".into());
    }
    chunks
        .enumerate()
        .map(|(i, sample)| {
            let start = u64::from_le_bytes(sample[0..8].try_into().unwrap());
            let end = u64::from_le_bytes(sample[8..16].try_into().unwrap());
            if start == 0 || end <= start {
                return Err(format!(
                    "missing or unordered GPU timestamps at sample {i} ({start}, {end})"
                ));
            }
            Ok((end - start) as f64 * f64::from(period_ns) / 1_000_000.)
        })
        .collect()
}

impl<'a> FrameTimestamps<'a> {
    /// Mark the first compute pass of a frame which ends in a later pass.
    /// Use the same frame index once at the final render pass.
    #[must_use]
    pub fn compute_start(self) -> wgpu::ComputePassTimestampWrites<'a> {
        wgpu::ComputePassTimestampWrites {
            query_set: self.query_set,
            beginning_of_pass_write_index: Some(self.start_index),
            end_of_pass_write_index: None,
        }
    }

    pub(crate) fn first_compute(self) -> Option<wgpu::ComputePassTimestampWrites<'a>> {
        (!self.started).then(|| self.compute_start())
    }

    pub(crate) fn after_start(mut self) -> Self {
        self.started = true;
        self
    }

    pub(crate) fn writes(
        self,
        start: bool,
        end: bool,
    ) -> Option<wgpu::RenderPassTimestampWrites<'a>> {
        let start = start && !self.started;
        (start || end).then_some(wgpu::RenderPassTimestampWrites {
            query_set: self.query_set,
            beginning_of_pass_write_index: start.then_some(self.start_index),
            end_of_pass_write_index: end.then_some(self.start_index + 1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_flight_frames_use_distinct_pairs_across_the_query_set_limit() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        });
        for invalid in [0, MAX_FRAMES + 1, u32::MAX] {
            assert!(FrameTimestampBatch::new(&device, &queue, invalid).is_err());
        }
        let batch = FrameTimestampBatch::new(&device, &queue, FRAMES_PER_SET + 1).unwrap();
        let a = batch.frame(0).unwrap().writes(true, false).unwrap();
        let b = batch.frame(1).unwrap().writes(false, true).unwrap();
        let last = batch
            .frame(FRAMES_PER_SET - 1)
            .unwrap()
            .writes(true, true)
            .unwrap();
        let next = batch
            .frame(FRAMES_PER_SET)
            .unwrap()
            .writes(true, true)
            .unwrap();
        assert_eq!(a.beginning_of_pass_write_index, Some(0));
        assert_eq!(a.end_of_pass_write_index, None);
        assert_eq!(b.beginning_of_pass_write_index, None);
        assert_eq!(b.end_of_pass_write_index, Some(3));
        assert_eq!(
            last.end_of_pass_write_index,
            Some(wgpu::QUERY_SET_MAX_QUERIES - 1)
        );
        assert_eq!(next.beginning_of_pass_write_index, Some(0));
        assert_eq!(next.end_of_pass_write_index, Some(1));
        assert_eq!(a.query_set, last.query_set);
        assert_ne!(a.query_set, next.query_set);
        let prefix = batch.frame(FRAMES_PER_SET).unwrap();
        assert!(prefix.first_compute().is_some());
        let running = prefix.after_start();
        assert!(running.first_compute().is_none());
        assert!(running.writes(true, false).is_none());
        assert!(
            running
                .writes(true, true)
                .unwrap()
                .beginning_of_pass_write_index
                .is_none()
        );
        let compute = batch.frame(FRAMES_PER_SET).unwrap().compute_start();
        assert_eq!(compute.query_set, next.query_set);
        assert_eq!(compute.beginning_of_pass_write_index, Some(0));
        assert_eq!(compute.end_of_pass_write_index, None);
        assert!(batch.frame(FRAMES_PER_SET + 1).is_none());
    }

    #[test]
    fn timestamp_pairs_use_exact_deltas_and_reject_missing_or_reversed_samples() {
        let mut bytes = vec![0u8; STRIDE as usize * 2];
        let start = u64::MAX - 2_000_000;
        for (i, chunk) in bytes.chunks_exact_mut(STRIDE as usize).enumerate() {
            chunk[..8].copy_from_slice(&start.to_le_bytes());
            chunk[8..16].copy_from_slice(&(start + (i as u64 + 1) * 1_000_000).to_le_bytes());
        }
        assert_eq!(decode(&bytes, 1.5).unwrap(), vec![1.5, 3.0]);
        assert!(decode(&bytes[1..], 1.).is_err());
        assert!(decode(&bytes, f32::NAN).is_err());
        bytes[8..16].copy_from_slice(&start.to_le_bytes());
        assert!(decode(&bytes, 1.).is_err());
        bytes[..16].fill(0);
        assert!(decode(&bytes, 1.).is_err());
    }
}
