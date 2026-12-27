//! Self-written RIFF/WAVE `.wav` reader for 16-bit PCM, 32-bit IEEE float and IMA ADPCM, which
//! takes a quarter of the space.

use crate::{AssetReader, WavStream};

/// Interleaved floating-point audio clip (`[-1.0, 1.0]`).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioClip {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl AudioClip {
    pub fn frame_count(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Encoding {
    Pcm16,
    Float32,
    Adpcm,
}

/// What a `.wav` file holds and where.
#[derive(Clone, Copy, Debug)]
pub struct WavHeader {
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    encoding: Encoding,
    /// The least that can be decoded on its own, in bytes and in frames.
    block_bytes: usize,
    block_frames: usize,
    data_start: u64,
    data_len: u64,
}

impl WavHeader {
    pub fn read(file: &AssetReader) -> Result<Self, String> {
        let u16_at = |b: &[u8], i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let u32_at = |b: &[u8], i| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let riff = file.read(0, 44).unwrap_or_default();
        if riff.len() < 44 || &riff[..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
            return Err("invalid RIFF/WAVE header".into());
        }
        let (mut fmt, mut data, mut fact) = (None, None, None);
        let mut pos = 12;
        while pos + 8 <= file.len() {
            let chunk = file.read(pos, 8)?;
            let size = u32_at(&chunk, 4) as u64;
            pos += 8;
            if pos + size > file.len() {
                return Err("truncated WAV chunk".into());
            }
            match &chunk[..4] {
                b"fmt " if size >= 16 => fmt = Some(file.read(pos, size.min(40) as usize)?),
                b"fact" if size >= 4 => fact = Some(u32_at(&file.read(pos, 4)?, 0) as usize),
                b"data" => data = Some((pos, size)),
                _ => {}
            }
            pos += size + (size & 1);
        }

        let (data_start, data_len) = data.ok_or("WAV missing data chunk")?;
        let fmt = fmt.ok_or("WAV missing valid fmt chunk")?;
        let (channels, sample_rate) = (u16_at(&fmt, 2), u32_at(&fmt, 4));
        if channels == 0 || sample_rate == 0 {
            return Err("WAV missing valid fmt chunk".into());
        }
        let (format, bits, width) = (u16_at(&fmt, 0), u16_at(&fmt, 14), channels as usize);
        let (encoding, block_bytes, block_frames) = match (format, bits) {
            (1, 16) => (Encoding::Pcm16, 2 * width, 1),
            (3, 32) => (Encoding::Float32, 4 * width, 1),
            (0x11, 4) => {
                let bytes = u16_at(&fmt, 12) as usize;
                if bytes <= 4 * width || !bytes.is_multiple_of(4 * width) {
                    return Err(format!("impossible ADPCM block of {bytes} bytes"));
                }
                (Encoding::Adpcm, bytes, (bytes / width - 4) * 2 + 1)
            }
            _ => return Err(format!("unsupported WAV format={format}, bits={bits}")),
        };
        // The last ADPCM block may be cut short, or filled up beyond the end of the sound.
        let rest = (data_len as usize % block_bytes) / (4 * width) * (4 * width);
        let mut frames = data_len as usize / block_bytes * block_frames;
        if encoding == Encoding::Adpcm {
            frames += (rest / width).saturating_sub(4) * 2 + (rest > 0) as usize;
            frames = fact.unwrap_or(frames).min(frames);
        }
        Ok(Self {
            sample_rate,
            channels,
            frames,
            encoding,
            block_bytes,
            block_frames,
            data_start,
            data_len,
        })
    }

    pub fn seconds(&self) -> f32 {
        self.frames as f32 / self.sample_rate as f32
    }

    /// Decodes about `count` frames from `first` on: up to the end of the sound or of a block, so
    /// that the next call can go on where this one ends. `first` has to be such an end or zero.
    pub fn decode(
        &self,
        file: &AssetReader,
        first: usize,
        count: usize,
    ) -> Result<Vec<f32>, String> {
        // Whoever asks for more than there is gets the rest.
        let left = self.frames.saturating_sub(first);
        if left == 0 {
            return Ok(Vec::new());
        }
        let blocks = count.min(left).div_ceil(self.block_frames) as u64;
        let start = (first / self.block_frames * self.block_bytes) as u64;
        let len = self.data_len.saturating_sub(start);
        let len = len.min(blocks * self.block_bytes as u64) as usize;
        let bytes = file.read(self.data_start + start, len)?;
        let mut out =
            Vec::with_capacity(blocks as usize * self.block_frames * self.channels as usize);
        match self.encoding {
            Encoding::Pcm16 => out.extend(
                bytes
                    .chunks_exact(2)
                    .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0),
            ),
            Encoding::Float32 => out.extend(bytes.chunks_exact(4).map(|c| {
                let sample = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                if sample.is_finite() { sample } else { 0.0 }
            })),
            Encoding::Adpcm => {
                for block in bytes.chunks(self.block_bytes) {
                    decode_adpcm(block, self.channels as usize, &mut out);
                }
            }
        }
        out.truncate(left * self.channels as usize);
        Ok(out)
    }
}

pub fn parse_wav(bytes: &[u8]) -> Result<AudioClip, String> {
    WavStream::new(AssetReader::from_bytes(bytes.to_vec()))?.load()
}

const ADPCM_INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
const ADPCM_STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// One channel of IMA ADPCM: the last sample and the size of the next step.
#[derive(Clone, Copy, Default)]
struct Adpcm {
    last: i32,
    index: i32,
}

impl Adpcm {
    fn decode(&mut self, code: u8) -> f32 {
        let step = ADPCM_STEP[self.index as usize];
        let mut diff = step >> 3;
        for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
            diff += if code & bit != 0 { part } else { 0 };
        }
        self.last += if code & 8 != 0 { -diff } else { diff };
        self.last = self.last.clamp(-32768, 32767);
        self.index = (self.index + ADPCM_INDEX[(code & 7) as usize]).clamp(0, 88);
        self.last as f32 / 32768.0
    }

    fn encode(&mut self, sample: i32) -> u8 {
        let step = ADPCM_STEP[self.index as usize];
        let off = sample - self.last;
        let size = (off.abs() * 4 / step).min(7) as u8;
        let code = if off < 0 { size | 8 } else { size };
        self.decode(code);
        code
    }
}

/// A block is a header with one sample per channel, then eight samples of each channel in turn.
fn decode_adpcm(block: &[u8], channels: usize, out: &mut Vec<f32>) {
    let head = 4 * channels;
    if block.len() < head {
        return;
    }
    let mut state = vec![Adpcm::default(); channels];
    for (s, h) in state.iter_mut().zip(block.chunks_exact(4)) {
        s.last = i16::from_le_bytes([h[0], h[1]]) as i32;
        s.index = h[2].min(88) as i32;
        out.push(s.last as f32 / 32768.0);
    }
    for group in block[head..].chunks_exact(head) {
        let start = out.len();
        out.resize(start + 8 * channels, 0.0);
        for (c, codes) in group.chunks_exact(4).enumerate() {
            for i in 0..8 {
                let code = codes[i / 2] >> (4 * (i % 2)) & 15;
                out[start + i * channels + c] = state[c].decode(code);
            }
        }
    }
}

/// RIFF file around encoded samples. `block` is their smallest unit in bytes and frames.
fn wrap_wav(
    clip: &AudioClip,
    format: u16,
    bits: u16,
    block: (usize, usize),
    data: &[u8],
) -> Vec<u8> {
    let extra: &[u8] = &(block.1 as u16).to_le_bytes();
    let extra = if format == 0x11 { extra } else { &[] };
    let fact = clip.frame_count() as u32;
    let mut out = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    out.extend((16 + if extra.is_empty() { 0 } else { 4u32 }).to_le_bytes());
    out.extend(format.to_le_bytes());
    out.extend(clip.channels.to_le_bytes());
    out.extend(clip.sample_rate.to_le_bytes());
    let byte_rate = clip.sample_rate as usize * block.0 / block.1;
    out.extend((byte_rate as u32).to_le_bytes());
    out.extend((block.0 as u16).to_le_bytes());
    out.extend(bits.to_le_bytes());
    if !extra.is_empty() {
        out.extend(2u16.to_le_bytes());
        out.extend(extra);
        out.extend(b"fact\x04\0\0\0");
        out.extend(fact.to_le_bytes());
    }
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    let size = out.len() as u32 - 8;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    out
}

/// Encodes an `AudioClip` as 16-bit PCM WAV (handy for tests and exports).
pub fn encode_wav_pcm16(clip: &AudioClip) -> Vec<u8> {
    let quantize = |s: &f32| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes();
    let data: Vec<u8> = clip.samples.iter().flat_map(quantize).collect();
    wrap_wav(clip, 1, 16, (clip.channels as usize * 2, 1), &data)
}

/// Encodes an `AudioClip` as IMA ADPCM, for long sounds.
pub fn encode_wav_adpcm(clip: &AudioClip) -> Vec<u8> {
    const GROUPS: usize = 126;
    let channels = clip.channels as usize;
    let block = (4 * channels * (GROUPS + 1), 8 * GROUPS + 1);
    let mut state = vec![Adpcm::default(); channels];
    let mut data = Vec::new();
    for frames in clip.samples.chunks(block.1 * channels) {
        let last = frames.len() / channels - 1;
        let sample = |frame: usize, c: usize| {
            (frames[frame.min(last) * channels + c].clamp(-1.0, 1.0) * 32767.0) as i32
        };
        for (c, s) in state.iter_mut().enumerate() {
            s.last = sample(0, c);
            if data.len() < 4 * channels {
                // A sound that starts at once does not have to wait for the steps to grow.
                let first = (sample(1, c) - s.last).abs();
                s.index = ADPCM_STEP.partition_point(|&step| step < first).min(88) as i32;
            }
            data.extend((s.last as i16).to_le_bytes());
            data.extend([s.index as u8, 0]);
        }
        for i in 0..GROUPS * channels {
            let (group, c) = (i / channels, i % channels);
            for pair in 0..4 {
                let at = 1 + 8 * group + 2 * pair;
                let low = state[c].encode(sample(at, c));
                data.push(low | state[c].encode(sample(at + 1, c)) << 4);
            }
        }
    }
    wrap_wav(clip, 0x11, 4, block, &data)
}
