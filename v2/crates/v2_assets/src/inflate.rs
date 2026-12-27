//! Self-written zlib/DEFLATE decoder for data whose unpacked size is known in advance.

/// Codes up to this length are found with one look at a table.
const FAST: u32 = 10;
const LENGTHS: usize = 288 + 32;
/// One byte of DEFLATE cannot stand for more than this many.
const MAX_RATIO: usize = 1032;

/// Bits, lowest first. Past the end there are zeros, which `overrun` tells apart.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buffer: u64,
    count: u32,
    overrun: u32,
}

impl Bits<'_> {
    /// Makes at least 32 bits available.
    fn refill(&mut self) {
        while self.count <= 56 {
            match self.data.get(self.pos) {
                Some(&byte) => self.buffer |= (byte as u64) << self.count,
                None => self.overrun += 8,
            }
            self.pos += 1;
            self.count += 8;
        }
    }

    fn take(&mut self, n: u32) -> u32 {
        if self.count < n {
            self.refill();
        }
        let value = (self.buffer & ((1 << n) - 1)) as u32;
        self.buffer >>= n;
        self.count -= n;
        value
    }

    /// Whether bits were taken that the data does not have.
    fn is_past_end(&self) -> bool {
        self.overrun > self.count
    }
}

/// Canonical Huffman code.
struct Code {
    /// `symbol << 4 | length` by the next `FAST` bits, 0 where the code is longer.
    fast: Vec<u16>,
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            counts[len as usize] += 1;
        }
        counts[0] = 0;
        let (mut left, mut used) = (1i32, 0);
        for &count in &counts[1..] {
            left = (left << 1) - count as i32;
            used += count;
            if left < 0 {
                return Err("damaged zlib data: too many codes".into());
            }
        }
        // Only a code with a single symbol may leave something out.
        if left > 0 && used > 1 {
            return Err("damaged zlib data: incomplete codes".into());
        }
        let (mut first, mut next) = ([0u16; 16], [0u16; 16]);
        for len in 1..16 {
            first[len] = first[len - 1] + counts[len - 1];
            next[len] = (next[len - 1] + counts[len - 1]) << 1;
        }
        let mut code = Self {
            fast: vec![0; 1 << FAST],
            counts,
            symbols: vec![0; used as usize],
        };
        for (symbol, &len) in lengths.iter().enumerate().filter(|(_, len)| **len > 0) {
            let len = len as usize;
            code.symbols[first[len] as usize] = symbol as u16;
            first[len] += 1;
            let bits = next[len].reverse_bits() >> (16 - len);
            next[len] += 1;
            if len as u32 <= FAST {
                for at in (bits as usize..1 << FAST).step_by(1 << len) {
                    code.fast[at] = (symbol as u16) << 4 | len as u16;
                }
            }
        }
        Ok(code)
    }

    fn read(&self, bits: &mut Bits) -> Result<usize, String> {
        if bits.count < 16 {
            bits.refill();
        }
        let entry = self.fast[(bits.buffer & ((1 << FAST) - 1)) as usize];
        if entry != 0 {
            bits.take(entry as u32 & 15);
            return Ok((entry >> 4) as usize);
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for &count in &self.counts[1..] {
            code |= bits.take(1) as i32;
            let count = count as i32;
            if code - first < count {
                return Ok(self.symbols[(index + code - first) as usize] as usize);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("damaged zlib data: unknown code".into())
    }
}

fn dynamic_codes(bits: &mut Bits) -> Result<(Code, Code), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let literals = bits.take(5) as usize + 257;
    let distances = bits.take(5) as usize + 1;
    let mut lengths = [0u8; 19];
    for &at in &ORDER[..bits.take(4) as usize + 4] {
        lengths[at] = bits.take(3) as u8;
    }
    let code = Code::new(&lengths)?;
    let (mut lengths, mut at) = ([0u8; LENGTHS], 0);
    while at < literals + distances {
        let (value, times) = match code.read(bits)? {
            16 if at == 0 => return Err("damaged zlib data: nothing to repeat".into()),
            16 => (lengths[at - 1], 3 + bits.take(2)),
            17 => (0, 3 + bits.take(3)),
            18 => (0, 11 + bits.take(7)),
            len => (len as u8, 1),
        };
        let end = at + times as usize;
        if end > literals + distances {
            return Err("damaged zlib data: too many code lengths".into());
        }
        lengths[at..end].fill(value);
        at = end;
    }
    Ok((
        Code::new(&lengths[..literals])?,
        Code::new(&lengths[literals..at])?,
    ))
}

fn fixed_codes() -> Result<(Code, Code), String> {
    let literal = |i| match i {
        0..144 => 8,
        144..256 => 9,
        256..280 => 7,
        _ => 8,
    };
    let lengths: [u8; 288] = std::array::from_fn(literal);
    Ok((Code::new(&lengths)?, Code::new(&[5; 32])?))
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // As many bytes as fit before the sums have to be reduced.
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += byte as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

/// Unpacks a zlib stream that has to hold exactly `size` bytes.
pub(crate) fn inflate_zlib(data: &[u8], size: usize) -> Result<Vec<u8>, String> {
    let truncated = || "truncated zlib data".to_string();
    let header = data.get(..2).ok_or_else(truncated)?;
    let is_plain = header[0] & 15 == 8 && header[0] >> 4 <= 7 && header[1] & 32 == 0;
    if !is_plain || !(header[0] as u32 * 256 + header[1] as u32).is_multiple_of(31) {
        return Err("invalid zlib header".into());
    }
    if size / MAX_RATIO > data.len() {
        return Err(truncated());
    }
    let mut bits = Bits {
        data,
        pos: 2,
        buffer: 0,
        count: 0,
        overrun: 0,
    };
    let mut out = Vec::with_capacity(size);
    let done = inflate_blocks(&mut bits, &mut out, size);
    if bits.is_past_end() {
        return Err(truncated());
    }
    done?;
    if out.len() != size {
        return Err(format!("zlib data holds {} bytes, not {size}", out.len()));
    }
    let at = bits.pos - bits.count as usize / 8;
    let sum = data.get(at..at + 4).ok_or_else(truncated)?;
    if sum != adler32(&out).to_be_bytes() {
        return Err("zlib checksum mismatch".into());
    }
    Ok(out)
}

/// Unpacks everything up to the checksum.
fn inflate_blocks(bits: &mut Bits, out: &mut Vec<u8>, size: usize) -> Result<(), String> {
    let too_much = || format!("zlib data holds more than the expected {size} bytes");
    loop {
        let is_last = bits.take(1) == 1;
        match bits.take(2) {
            0 => {
                bits.take(bits.count % 8);
                let (len, check) = (bits.take(16), bits.take(16));
                if len != !check & 0xFFFF {
                    return Err("damaged zlib data: stored block".into());
                }
                let start = bits.pos - bits.count as usize / 8;
                let stored = bits.data.get(start..start + len as usize);
                let stored = stored.ok_or("truncated zlib data")?;
                if out.len() + stored.len() > size {
                    return Err(too_much());
                }
                out.extend_from_slice(stored);
                (bits.pos, bits.buffer, bits.count) = (start + stored.len(), 0, 0);
            }
            kind @ (1 | 2) => {
                let (literals, distances) = match kind {
                    1 => fixed_codes()?,
                    _ => dynamic_codes(bits)?,
                };
                inflate_block(bits, &literals, &distances, out, size)
                    .map_err(|e| e.unwrap_or_else(too_much))?;
            }
            _ => return Err("damaged zlib data: unknown block".into()),
        }
        if is_last {
            return Ok(());
        }
    }
}

/// The error is `None` when the data does not fit into `size` bytes.
fn inflate_block(
    bits: &mut Bits,
    literals: &Code,
    distances: &Code,
    out: &mut Vec<u8>,
    size: usize,
) -> Result<(), Option<String>> {
    let bad = |what: &str| Some(format!("damaged zlib data: {what}"));
    loop {
        let symbol = literals.read(bits)?;
        match symbol {
            0..256 if out.len() == size => return Err(None),
            0..256 => out.push(symbol as u8),
            256 => return Ok(()),
            257..286 => {
                let len = match symbol - 257 {
                    s @ 0..8 => s + 3,
                    28 => 258,
                    s => {
                        let extra = s as u32 / 4 - 1;
                        ((4 + s % 4) << extra) + 3 + bits.take(extra) as usize
                    }
                };
                let distance = match distances.read(bits)? {
                    s @ 0..4 => s + 1,
                    s @ 4..30 => {
                        let extra = s as u32 / 2 - 1;
                        ((2 + s % 2) << extra) + 1 + bits.take(extra) as usize
                    }
                    _ => return Err(bad("unknown distance")),
                };
                if distance > out.len() {
                    return Err(bad("distance before the start"));
                }
                if out.len() + len > size {
                    return Err(None);
                }
                let from = out.len() - distance;
                // What is copied may be part of the source, which then grows with every round.
                let end = out.len() + len;
                while out.len() < end {
                    let there = (out.len() - from).min(end - out.len());
                    out.extend_from_within(from..from + there);
                }
            }
            _ => return Err(bad("unknown length")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made with zlib from `text()`: stored, fixed and dynamic blocks.
    const STORED: &[u8] = include_bytes!("../tests/data/stored.z");
    const FIXED: &[u8] = include_bytes!("../tests/data/fixed.z");
    const DYNAMIC: &[u8] = include_bytes!("../tests/data/dynamic.z");

    fn text() -> Vec<u8> {
        let line = |i: u32| format!("{i} {} voxels and {}\n", i * i % 97, i * 7919 % 1013);
        (0..400).map(line).collect::<String>().into_bytes()
    }

    #[test]
    fn inflate_reads_all_block_types() {
        let want = text();
        for (data, kind) in [(STORED, 0), (FIXED, 1), (DYNAMIC, 2)] {
            assert_eq!(data[2] >> 1 & 3, kind, "type of the first block");
            assert!(inflate_zlib(data, want.len()).unwrap() == want, "{kind}");
        }
        assert_eq!(
            inflate_zlib(b"\x78\x9c\x03\x00\x00\x00\x00\x01", 0),
            Ok(vec![])
        );
    }

    #[test]
    fn inflate_needs_complete_codes() {
        assert!(Code::new(&[1, 2, 2]).is_ok());
        assert!(Code::new(&[0, 1, 0]).is_ok(), "a single one");
        let error = |lengths: &[u8]| Code::new(lengths).map(|_| ()).unwrap_err();
        assert!(error(&[1, 1, 1]).contains("too many"));
        assert!(error(&[2, 2, 2]).contains("incomplete"));
    }

    #[test]
    fn inflate_rejects_truncated_and_oversized_data() {
        let size = text().len();
        for data in [STORED, FIXED, DYNAMIC] {
            for cut in [0, 1, 2, 3, 40, data.len() / 2, data.len() - 5] {
                let error = inflate_zlib(&data[..cut], size).unwrap_err();
                assert!(error.contains("truncated"), "{cut}: {error}");
            }
            // The checksum is a part of the data, too.
            assert!(inflate_zlib(&data[..data.len() - 1], size).is_err());
            // Whether a letter is too much or something repeated.
            for size in size - 60..size {
                let error = inflate_zlib(data, size).unwrap_err();
                assert!(error.contains("more than"), "{error}");
            }
            let error = inflate_zlib(data, size + 1).unwrap_err();
            assert!(error.contains("not"), "{error}");
            let mut damaged = data.to_vec();
            *damaged.last_mut().unwrap() ^= 1;
            let error = inflate_zlib(&damaged, size).unwrap_err();
            assert!(error.contains("checksum"), "{error}");
        }
        for (data, why) in [
            (&b"\x79\x9c\x03\x00\x00\x00\x00\x01"[..], "header"),
            (b"\x78\x9d\x03\x00\x00\x00\x00\x01", "header"),
            (
                b"\x78\x01\x01\x00\x00\xfe\xff\x00\x00\x00\x01",
                "stored block",
            ),
            (b"\x78\x01\x07\x00\x00\x00\x00\x01", "unknown block"),
        ] {
            let error = inflate_zlib(data, 0).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        // Refused before the memory is asked for.
        let error = inflate_zlib(DYNAMIC, usize::MAX).unwrap_err();
        assert!(error.contains("truncated"), "{error}");
    }
}
