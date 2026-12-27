//! Self-written PNG reader: every colour type and depth, transparency and interlacing.

use crate::image::{ImageData, check_size};
use crate::inflate::inflate_zlib;
use crate::pak::crc32;

pub(crate) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// First column and row of each pass of an interlaced picture, and the steps between them.
const PASSES: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];

struct Header {
    width: usize,
    height: usize,
    depth: usize,
    color: u8,
    interlaced: bool,
}

impl Header {
    fn read(data: &[u8]) -> Result<Self, String> {
        let data: &[u8; 13] = data.try_into().map_err(|_| "invalid PNG header")?;
        let number = |at: usize| u32::from_be_bytes([0, 1, 2, 3].map(|i| data[at + i])) as usize;
        let header = Self {
            width: number(0),
            height: number(4),
            depth: data[8] as usize,
            color: data[9],
            interlaced: data[12] == 1,
        };
        let fits = match header.color {
            0 => matches!(header.depth, 1 | 2 | 4 | 8 | 16),
            3 => matches!(header.depth, 1 | 2 | 4 | 8),
            2 | 4 | 6 => matches!(header.depth, 8 | 16),
            _ => false,
        };
        if !fits || data[10] != 0 || data[11] != 0 || data[12] > 1 {
            return Err("invalid PNG header".into());
        }
        Ok(header)
    }

    fn channels(&self) -> usize {
        match self.color {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        }
    }

    fn row_bytes(&self, width: usize) -> usize {
        (width * self.channels() * self.depth).div_ceil(8)
    }

    /// Size of each pass with its place in the picture.
    fn passes(&self) -> Vec<(usize, usize, [usize; 4])> {
        if !self.interlaced {
            return vec![(self.width, self.height, [0, 0, 1, 1])];
        }
        let size = |[x, y, dx, dy]: [usize; 4]| {
            let count = |all: usize, first, step| all.saturating_sub(first).div_ceil(step);
            let (w, h) = (count(self.width, x, dx), count(self.height, y, dy));
            (w, h, [x, y, dx, dy])
        };
        let passes = PASSES.into_iter().map(size);
        passes.filter(|(w, h, _)| *w > 0 && *h > 0).collect()
    }
}

/// Checks the size of the picture against `side` and `budget` before anything is unpacked.
pub(crate) fn decode(bytes: &[u8], side: usize, budget: usize) -> Result<ImageData, String> {
    let mut rest = bytes.strip_prefix(SIGNATURE).ok_or("not a PNG file")?;
    let mut header = None;
    let (mut palette, mut transparent): (&[u8], &[u8]) = (&[], &[]);
    let mut packed = Vec::new();
    loop {
        let start = rest.get(..8).ok_or("truncated PNG")?;
        let len = u32::from_be_bytes([0, 1, 2, 3].map(|i| start[i])) as usize;
        let body = rest.get(8..).and_then(|r| r.get(..len));
        let data = body.ok_or("truncated PNG")?;
        let sum = rest.get(8 + len..12 + len).ok_or("truncated PNG")?;
        let tag = &start[4..];
        if sum != crc32(&rest[4..8 + len]).to_be_bytes() {
            return Err("PNG checksum mismatch".into());
        }
        rest = &rest[12 + len..];
        match tag {
            b"IHDR" if header.is_none() => {
                let h = Header::read(data)?;
                check_size(h.width, h.height, side, budget)?;
                header = Some(h);
            }
            _ if header.is_none() => return Err("PNG without a header".into()),
            b"PLTE" => palette = data,
            b"tRNS" => transparent = data,
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => break,
            _ if tag[0] & 32 == 0 => {
                let name = String::from_utf8_lossy(tag);
                return Err(format!("unsupported PNG chunk `{name}`"));
            }
            _ => {}
        }
    }
    let header = header.ok_or("PNG without a header")?;
    if header.color == 3 && palette.is_empty() {
        return Err("PNG without a palette".into());
    }
    let passes = header.passes();
    let size = passes
        .iter()
        .map(|&(w, h, _)| (header.row_bytes(w) + 1) * h);
    let mut raw = inflate_zlib(&packed, size.sum())?;
    let look = Look::new(&header, palette, transparent)?;

    let mut rgba = vec![0; header.width * header.height * 4];
    let pixel = (header.channels() * header.depth).div_ceil(8);
    let mut data = &mut raw[..];
    for (width, height, [x, y, dx, dy]) in passes {
        let row = header.row_bytes(width);
        let (pass, others) = data.split_at_mut((row + 1) * height);
        data = others;
        unfilter(pass, row, pixel)?;
        for (i, line) in pass.chunks_exact(row + 1).enumerate() {
            let out = &mut rgba[((y + i * dy) * header.width + x) * 4..];
            look.expand(&line[1..], width, out, dx * 4)?;
        }
    }
    Ok(ImageData {
        width: header.width as u32,
        height: header.height as u32,
        rgba,
    })
}

fn unfilter(data: &mut [u8], row: usize, pixel: usize) -> Result<(), String> {
    let first = vec![0; row + 1];
    let mut above: &[u8] = &first;
    for line in data.chunks_exact_mut(row + 1) {
        let (kind, now) = line.split_at_mut(1);
        let up = &above[1..];
        match kind[0] {
            0 => {}
            1 => {
                for i in pixel..row {
                    now[i] = now[i].wrapping_add(now[i - pixel]);
                }
            }
            2 => {
                for (now, up) in now.iter_mut().zip(up) {
                    *now = now.wrapping_add(*up);
                }
            }
            3 => {
                for i in 0..row {
                    let left = if i < pixel { 0 } else { now[i - pixel] };
                    let mean = (left as u16 + up[i] as u16) / 2;
                    now[i] = now[i].wrapping_add(mean as u8);
                }
            }
            4 => match pixel {
                1 => add_paeth::<1>(now, up),
                2 => add_paeth::<2>(now, up),
                3 => add_paeth::<3>(now, up),
                4 => add_paeth::<4>(now, up),
                6 => add_paeth::<6>(now, up),
                _ => add_paeth::<8>(now, up),
            },
            kind => return Err(format!("unknown PNG filter {kind}")),
        }
        above = line;
    }
    Ok(())
}

/// `N` is the number of bytes of a pixel, known in advance because this is the slowest filter.
fn add_paeth<const N: usize>(now: &mut [u8], up: &[u8]) {
    let (mut left, mut corner) = ([0; N], [0; N]);
    let above = up.as_chunks::<N>().0;
    for (now, up) in now.as_chunks_mut::<N>().0.iter_mut().zip(above) {
        for i in 0..N {
            now[i] = now[i].wrapping_add(paeth(left[i], up[i], corner[i]));
        }
        (left, corner) = (*now, *up);
    }
}

/// The neighbour nearest to `left + up - corner`, without branches that nobody can foresee.
#[inline(always)]
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (left as i16, up as i16, corner as i16);
    let (da, db, dc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    let (guess, off) = if db < da { (up, db) } else { (left, da) };
    if dc < off { corner } else { guess }
}

/// What the samples of a picture mean.
struct Look {
    channels: usize,
    depth: usize,
    /// Colours of a palette or of the grey levels of a shallow picture.
    table: Vec<[u8; 4]>,
    /// The one colour that is transparent, as it is stored.
    hidden: Vec<u8>,
}

impl Look {
    fn new(header: &Header, palette: &[u8], transparent: &[u8]) -> Result<Self, String> {
        let (depth, channels) = (header.depth, header.channels());
        let (mut table, mut hidden) = (Vec::new(), Vec::new());
        if header.color == 3 {
            if !palette.len().is_multiple_of(3) || palette.len() / 3 > 1 << depth {
                return Err("invalid PNG palette".into());
            }
            let color = |(i, c): (usize, &[u8])| {
                let alpha = transparent.get(i).copied().unwrap_or(255);
                [c[0], c[1], c[2], alpha]
            };
            table = palette.chunks_exact(3).enumerate().map(color).collect();
        } else if !transparent.is_empty() && header.color != 4 && header.color != 6 {
            if transparent.len() != channels * 2 {
                return Err("invalid PNG transparency".into());
            }
            hidden = match depth {
                16 => transparent.to_vec(),
                _ => transparent.chunks_exact(2).map(|c| c[1]).collect(),
            };
        }
        if header.color == 0 && depth < 8 {
            let top = (1 << depth) - 1;
            let grey = |i: usize| {
                let v = (i * 255 / top) as u8;
                let is_hidden = hidden.first().is_some_and(|&h| h as usize == i);
                [v, v, v, if is_hidden { 0 } else { 255 }]
            };
            table = (0..=top).map(grey).collect();
        }
        Ok(Self {
            channels,
            depth,
            table,
            hidden,
        })
    }

    /// Writes the pixels of a line, `step` bytes apart.
    fn expand(&self, line: &[u8], width: usize, out: &mut [u8], step: usize) -> Result<(), String> {
        let out = out.chunks_mut(step);
        if !self.table.is_empty() {
            let mask = (1usize << self.depth) - 1;
            for (i, out) in (0..width).zip(out) {
                let bit = i * self.depth;
                let shift = 8 - self.depth - bit % 8;
                let color = self.table.get((line[bit / 8] >> shift) as usize & mask);
                let color = color.ok_or("PNG colour outside the palette")?;
                out[..4].copy_from_slice(color);
            }
            return Ok(());
        }
        let size = self.depth / 8;
        for (sample, out) in line.chunks_exact(self.channels * size).zip(out) {
            let at = |i: usize| match size {
                1 => sample[i],
                _ => {
                    let v = u16::from_be_bytes([sample[i * 2], sample[i * 2 + 1]]) as u32;
                    ((v + 128) / 257) as u8
                }
            };
            let alpha = if sample == self.hidden { 0 } else { 255 };
            let color = match self.channels {
                1 => [at(0), at(0), at(0), alpha],
                2 => [at(0), at(0), at(0), at(1)],
                3 => [at(0), at(1), at(2), alpha],
                _ => [at(0), at(1), at(2), at(3)],
            };
            out[..4].copy_from_slice(&color);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut body = tag.to_vec();
        body.extend_from_slice(data);
        let sum = crc32(&body).to_be_bytes();
        [&(data.len() as u32).to_be_bytes()[..], &body, &sum].concat()
    }

    /// Writes with stored blocks what `sample` tells about every channel of every pixel.
    fn write(
        (width, height, depth, color): (usize, usize, usize, u8),
        interlaced: bool,
        filter: impl Fn(usize) -> u8,
        extra: &[u8],
        sample: impl Fn(usize, usize, usize) -> u16,
    ) -> Vec<u8> {
        let mut head = [width as u32, height as u32].map(u32::to_be_bytes).concat();
        head.extend([depth as u8, color, 0, 0, interlaced as u8]);
        let header = Header::read(&head).unwrap();
        let (channels, pixel) = (header.channels(), (header.channels() * depth).div_ceil(8));
        let mut raw = Vec::new();
        for (w, h, [x, y, dx, dy]) in header.passes() {
            let mut above = vec![0u8; header.row_bytes(w)];
            for row in 0..h {
                let mut line = vec![0u8; header.row_bytes(w)];
                for i in 0..w * channels {
                    let v = sample(x + i / channels * dx, y + row * dy, i % channels);
                    match depth {
                        16 => line[i * 2..i * 2 + 2].copy_from_slice(&v.to_be_bytes()),
                        8 => line[i] = v as u8,
                        _ => line[i * depth / 8] |= (v as u8) << (8 - depth - i * depth % 8),
                    }
                }
                let kind = filter(row);
                raw.push(kind);
                for i in 0..line.len() {
                    let near = |l: &[u8]| if i < pixel { 0 } else { l[i - pixel] };
                    let (left, up, corner) = (near(&line), above[i], near(&above));
                    raw.push(line[i].wrapping_sub(match kind {
                        1 => left,
                        2 => up,
                        3 => ((left as u16 + up as u16) / 2) as u8,
                        4 => paeth(left, up, corner),
                        _ => 0,
                    }));
                }
                above = line;
            }
        }
        let mut packed = vec![0x78, 1];
        for (i, part) in raw.chunks(999).enumerate() {
            let len = part.len() as u16;
            packed.push(((i + 1) * 999 >= raw.len()) as u8);
            packed.extend([len.to_le_bytes(), (!len).to_le_bytes()].concat());
            packed.extend(part);
        }
        let sum = raw.iter().fold((1u32, 0u32), |(a, b), &v| {
            let a = (a + v as u32) % 65521;
            (a, (b + a) % 65521)
        });
        packed.extend((sum.1 << 16 | sum.0).to_be_bytes());
        // In two pieces, as real files have them.
        let (one, two) = packed.split_at(packed.len() / 2);
        [
            SIGNATURE,
            &chunk(b"IHDR", &head),
            extra,
            &chunk(b"IDAT", one),
            &chunk(b"IDAT", two),
            &chunk(b"tIME", &[0; 7]),
            &chunk(b"IEND", &[]),
        ]
        .concat()
    }

    fn read(bytes: &[u8]) -> Result<ImageData, String> {
        decode(bytes, 64, 1 << 20)
    }

    const KINDS: [(u8, &[usize]); 5] = [
        (0, &[1, 2, 4, 8, 16]),
        (2, &[8, 16]),
        (3, &[1, 2, 4, 8]),
        (4, &[8, 16]),
        (6, &[8, 16]),
    ];

    fn noise(x: usize, y: usize, channel: usize) -> u32 {
        ((x * 7919 + y * 104_729 + channel * 1_299_709 + 12_345) as u32).wrapping_mul(2_654_435_761)
    }

    #[test]
    fn png_reads_every_colour_type_depth_and_filter() {
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
        for (color, depths) in KINDS {
            for &depth in depths {
                let sample = |x, y, c| (noise(x, y, c) >> 8) as u16 & ((1u32 << depth) - 1) as u16;
                let table = chunk(b"PLTE", &palette[..3 << depth.min(8)]);
                let extra = if color == 3 { &table[..] } else { &[] };
                for filter in 0..6 {
                    let filters = |row: usize| if filter == 5 { row as u8 % 5 } else { filter };
                    let png = write((13, 9, depth, color), false, filters, extra, sample);
                    let image = read(&png).unwrap();
                    assert_eq!((image.width, image.height), (13, 9));
                    for (i, got) in image.rgba.chunks(4).enumerate() {
                        let at = |c| {
                            let v = sample(i % 13, i / 13, c) as u32;
                            match depth {
                                16 => ((v + 128) / 257) as u8,
                                _ => (v * 255 / ((1 << depth) - 1)) as u8,
                            }
                        };
                        let want = match color {
                            0 => [at(0), at(0), at(0), 255],
                            2 => [at(0), at(1), at(2), 255],
                            3 => {
                                let v = sample(i % 13, i / 13, 0) as u8;
                                [v, 255 - v, v / 2, 255]
                            }
                            4 => [at(0), at(0), at(0), at(1)],
                            _ => [at(0), at(1), at(2), at(3)],
                        };
                        assert_eq!(got, want, "type {color} depth {depth} filter {filter}");
                    }
                }
            }
        }
    }

    #[test]
    fn png_interlaced_equals_plain() {
        let palette = chunk(b"PLTE", &[200; 768]);
        for (color, depths) in KINDS {
            for &depth in depths {
                for (w, h) in [(1, 1), (2, 5), (5, 2), (13, 9), (16, 16)] {
                    let sample =
                        |x, y, c| (noise(x, y, c) >> 8) as u16 & ((1u32 << depth) - 1) as u16;
                    let extra = &palette[..];
                    let extra = if color == 3 && depth == 8 { extra } else { &[] };
                    if color == 3 && depth < 8 {
                        continue;
                    }
                    let both = [false, true]
                        .map(|i| write((w, h, depth, color), i, |row| row as u8 % 5, extra, sample))
                        .map(|png| read(&png).unwrap());
                    assert!(both[0] == both[1], "{w}x{h} type {color} depth {depth}");
                }
            }
        }
    }

    #[test]
    fn png_rounds_16_bits_to_the_nearest_byte() {
        let values = [0u16, 128, 129, 0x01FF, 0x7FFF, 0xFEFF, 0xFFFF];
        let bytes = write((7, 1, 16, 0), false, |_| 0, &[], |x, _, _| values[x]);
        let got = decode(&bytes, 256, 1 << 20).unwrap();
        let grey: Vec<_> = got.rgba.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(grey, [0, 0, 1, 2, 127, 254, 255]);
    }

    #[test]
    fn png_transparency_of_every_kind() {
        let row = |color, depth, extra: &[u8]| {
            let sample = |x: usize, _, _| match depth {
                16 => 256 * x as u16 + 7,
                _ => x as u16,
            };
            let png = write((3, 1, depth, color), false, |_| 0, extra, sample);
            let rgba = read(&png).unwrap().rgba;
            [3, 7, 11].map(|i| rgba[i])
        };
        let hide = |data: &[u8]| chunk(b"tRNS", data);
        assert_eq!(row(0, 8, &hide(&[0, 1])), [255, 0, 255]);
        assert_eq!(row(0, 2, &hide(&[0, 2])), [255, 255, 0]);
        assert_eq!(row(2, 8, &hide(&[0, 1, 0, 1, 0, 1])), [255, 0, 255]);
        // All 16 bits have to be the same.
        assert_eq!(row(0, 16, &hide(&[1, 7])), [255, 0, 255]);
        assert_eq!(row(0, 16, &hide(&[1, 8])), [255, 255, 255]);
        let palette = [chunk(b"PLTE", &[9; 12]), hide(&[10, 20])].concat();
        assert_eq!(row(3, 2, &palette), [10, 20, 255]);
    }

    #[test]
    fn png_with_a_broken_table_is_refused() {
        let error = |color, depth, extra: &[u8]| {
            let png = write((4, 4, depth, color), false, |_| 0, extra, |_, _, _| 0);
            read(&png).unwrap_err()
        };
        let palette = |size| chunk(b"PLTE", &vec![0; size]);
        assert!(error(3, 1, &palette(9)).contains("palette"), "too many");
        assert!(error(3, 8, &palette(10)).contains("palette"), "not whole");
        let hide = |size| chunk(b"tRNS", &vec![0; size]);
        assert!(error(0, 8, &hide(1)).contains("transparency"));
        assert!(error(2, 8, &hide(2)).contains("transparency"));
        let head = [0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0];
        assert!(Header::read(&head).is_ok());
        for (at, value) in [(8, 4), (8, 3), (9, 1), (9, 5), (10, 1), (11, 1), (12, 2)] {
            let mut head = head;
            head[at] = value;
            assert!(Header::read(&head).is_err(), "{at} {value}");
        }
    }

    #[test]
    fn png_with_a_bad_crc_is_refused() {
        let good = write(
            (4, 4, 8, 6),
            false,
            |_| 0,
            &[],
            |x, y, c| (x + y + c) as u16,
        );
        assert!(read(&good).is_ok());
        let refused = |bytes: &[u8], why: &str| {
            let error = read(bytes).unwrap_err();
            assert!(error.contains(why), "{why}: {error}");
        };
        let mut damaged = good.clone();
        damaged[60] ^= 1;
        refused(&damaged, "checksum");
        refused(&good[..good.len() - 1], "truncated");
        let with = |extra: &[u8]| write((4, 4, 8, 6), false, |_| 0, extra, |_, _, _| 0);
        refused(&with(&chunk(b"ABCD", &[])), "unsupported PNG chunk `ABCD`");
        assert!(read(&with(&chunk(b"abcd", &[]))).is_ok());
        refused(
            &write((4, 4, 8, 6), false, |_| 5, &[], |_, _, _| 0),
            "filter",
        );
        refused(
            &write((4, 4, 8, 3), false, |_| 0, &[], |_, _, _| 0),
            "palette",
        );
        let short = chunk(b"PLTE", &[1, 2, 3]);
        let bad = write((4, 4, 8, 3), false, |_| 0, &short, |_, _, _| 1);
        refused(&bad, "outside the palette");
        // The size is refused before anything is unpacked.
        refused(&write((65, 1, 8, 0), false, |_| 0, &[], |_, _, _| 0), "64");
        assert!(decode(&good, 64, 63).unwrap_err().contains("MiB"));
    }
}
