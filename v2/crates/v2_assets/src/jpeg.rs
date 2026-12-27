//! Self-written JPEG reader: baseline and progressive Huffman coding, 8 bits, grey or colour.

use crate::image::{ImageData, check_size};

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
/// Codes up to this length are found with one look at a table.
const FAST: u32 = 9;
/// A small file could make the reader go over a large picture again and again.
const MAX_SCANS: u32 = 100;

fn damaged<T>(what: &str) -> Result<T, String> {
    Err(format!("damaged JPEG: {what}"))
}

struct Huffman {
    /// `symbol << 8 | length` by the next `FAST` bits, 0 where the code is longer.
    fast: Vec<u16>,
    /// First code after those of each length, moved to the top of 16 bits.
    limits: [u32; 17],
    /// What to add to a code of each length to get the place of its symbol.
    offsets: [i32; 17],
    symbols: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8], symbols: &[u8]) -> Result<Self, String> {
        let mut table = Self {
            fast: vec![0; 1 << FAST],
            limits: [0; 17],
            offsets: [0; 17],
            symbols: symbols.to_vec(),
        };
        let (mut code, mut at) = (0u32, 0usize);
        for len in 1..=16 {
            let count = counts[len - 1] as usize;
            table.offsets[len] = at as i32 - code as i32;
            if code as usize + count > 1 << len {
                return damaged("too many codes");
            }
            for &symbol in &symbols[at..at + count] {
                if len as u32 <= FAST {
                    let (from, size) = ((code as usize) << (FAST as usize - len), FAST as usize);
                    let entry = (symbol as u16) << 8 | len as u16;
                    table.fast[from..from + (1 << (size - len))].fill(entry);
                }
                code += 1;
            }
            at += count;
            table.limits[len] = code << (16 - len);
            code <<= 1;
        }
        Ok(table)
    }
}

/// Bits of one scan, highest first. Past the end there are zeros, which `overrun` tells apart.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buffer: u64,
    count: u32,
    overrun: u32,
}

impl Bits<'_> {
    fn refill(&mut self) {
        while self.count <= 56 {
            let byte = match self.data.get(self.pos) {
                Some(0xFF) if self.data.get(self.pos + 1) != Some(&0) => None,
                Some(&byte) => {
                    self.pos += if byte == 0xFF { 2 } else { 1 };
                    Some(byte)
                }
                None => None,
            };
            if byte.is_none() {
                self.overrun += 8;
            }
            self.buffer |= (byte.unwrap_or(0) as u64) << (56 - self.count);
            self.count += 8;
        }
    }

    /// The next bits without taking them. At most 16.
    fn peek(&mut self, n: u32) -> u32 {
        if self.count < n {
            self.refill();
        }
        (self.buffer >> 1 >> (63 - n)) as u32
    }

    fn skip(&mut self, n: u32) {
        self.buffer <<= n;
        self.count -= n;
    }

    fn take(&mut self, n: u32) -> u32 {
        let value = self.peek(n);
        self.skip(n);
        value
    }

    fn symbol(&mut self, table: &Huffman) -> Result<u8, String> {
        let bits = self.peek(16);
        let entry = table.fast[(bits >> (16 - FAST)) as usize];
        if entry != 0 {
            self.skip(entry as u32 & 255);
            return Ok((entry >> 8) as u8);
        }
        for len in FAST as usize + 1..=16 {
            if bits < table.limits[len] {
                self.skip(len as u32);
                let at = (bits >> (16 - len)) as i32 + table.offsets[len];
                return Ok(table.symbols[at as usize]);
            }
        }
        damaged("unknown code")
    }

    /// A number of `n` bits in which a leading zero means that it is negative.
    fn signed(&mut self, n: u32) -> i32 {
        let value = self.take(n) as i32;
        if n > 0 && value < 1 << (n - 1) {
            value - (1 << n) + 1
        } else {
            value
        }
    }

    fn is_past_end(&self) -> bool {
        self.overrun > self.count
    }

    /// Goes on after the restart marker with this number.
    fn restart(&mut self, number: u32) -> Result<(), String> {
        self.refill();
        let marker = [0xFF, 0xD0 + (number % 8) as u8];
        if self.data.get(self.pos..self.pos + 2) != Some(&marker) {
            return damaged("no restart marker");
        }
        self.pos += 2;
        (self.buffer, self.count, self.overrun) = (0, 0, 0);
        Ok(())
    }
}

struct Component {
    id: u8,
    /// Blocks in one unit of the interleaved picture.
    across: usize,
    down: usize,
    quant: usize,
    /// The table of that number when its first scan began.
    factors: Option<[u16; 64]>,
    /// Size in samples, and in blocks with those that only fill up the last units.
    size: (usize, usize),
    blocks: (usize, usize),
    coefficients: Vec<i16>,
    is_read: bool,
}

/// Which coefficients a scan has, and which bits of them.
struct Band {
    from: usize,
    to: usize,
    /// Whether it adds a bit to what is known.
    refines: bool,
    shift: u32,
}

struct Decoder {
    width: usize,
    height: usize,
    progressive: bool,
    components: Vec<Component>,
    quants: [Option<[u16; 64]>; 4],
    dc: [Option<Huffman>; 4],
    ac: [Option<Huffman>; 4],
    restart: usize,
    /// How the colours are stored, when an Adobe program tells it.
    transform: Option<u8>,
}

/// Checks the size of the picture against `side` and `budget` before anything is unpacked.
pub(crate) fn decode(bytes: &[u8], side: usize, budget: usize) -> Result<ImageData, String> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return Err("not a JPEG file".into());
    }
    let mut decoder = Decoder {
        width: 0,
        height: 0,
        progressive: false,
        components: Vec::new(),
        quants: [None; 4],
        dc: [const { None }; 4],
        ac: [const { None }; 4],
        restart: 0,
        transform: None,
    };
    let (mut at, mut scans) = (2, 0);
    loop {
        if bytes.get(at).is_some_and(|&b| b != 0xFF) {
            return damaged("no marker where one should be");
        }
        while bytes.get(at) == Some(&0xFF) {
            at += 1;
        }
        let marker = *bytes.get(at).ok_or("truncated JPEG")?;
        at += 1;
        match marker {
            0xD9 => break,
            // These have no length.
            0x01 | 0xD0..=0xD7 => continue,
            _ => {}
        }
        let size = bytes.get(at..at + 2).ok_or("truncated JPEG")?;
        let size = u16::from_be_bytes([size[0], size[1]]) as usize;
        let data = bytes.get(at + 2..at + size).ok_or("truncated JPEG")?;
        at += size;
        match marker {
            0xC0..=0xC2 => decoder.read_frame(data, marker, side, budget, bytes.len())?,
            0xC4 => decoder.read_codes(data)?,
            0xC9..=0xCF => {
                return Err("JPEG with arithmetic coding is not supported".into());
            }
            0xC3 | 0xC5..=0xC7 => {
                return Err("lossless and hierarchical JPEG are not supported".into());
            }
            0xDB => decoder.read_quants(data)?,
            0xDD => {
                let data = data.get(..2).ok_or("truncated JPEG")?;
                decoder.restart = u16::from_be_bytes([data[0], data[1]]) as usize;
            }
            0xEE if data.starts_with(b"Adobe") => decoder.transform = data.get(11).copied(),
            0xDA => {
                scans += 1;
                if scans > MAX_SCANS {
                    return Err(format!("JPEG with more than {MAX_SCANS} scans"));
                }
                at = decoder.read_scan(data, bytes, at)?;
            }
            _ => {}
        }
    }
    if decoder.components.is_empty() || decoder.components.iter().any(|c| !c.is_read) {
        return Err("truncated JPEG".into());
    }
    decoder.picture()
}

impl Decoder {
    fn read_frame(
        &mut self,
        data: &[u8],
        marker: u8,
        side: usize,
        budget: usize,
        file: usize,
    ) -> Result<(), String> {
        let head = data.get(..6).ok_or("truncated JPEG")?;
        if !self.components.is_empty() {
            return damaged("two pictures in one file");
        }
        if head[0] != 8 {
            return Err(format!("JPEG with {} bits is not supported", head[0]));
        }
        self.height = u16::from_be_bytes([head[1], head[2]]) as usize;
        self.width = u16::from_be_bytes([head[3], head[4]]) as usize;
        check_size(self.width, self.height, side, budget)?;
        self.progressive = marker == 0xC2;
        let list = &data[6..];
        match head[5] {
            1 | 3 if list.len() == head[5] as usize * 3 => {}
            4 => return Err("CMYK JPEG is not supported".into()),
            n => return Err(format!("JPEG with {n} components is not supported")),
        }
        let mut factors: Vec<_> = list
            .chunks_exact(3)
            .map(|c| (c[1] as usize >> 4, c[1] as usize & 15))
            .collect();
        if factors
            .iter()
            .any(|(h, v)| !(1..=2).contains(h) || !(1..=2).contains(v))
        {
            return Err("JPEG sampling factors other than 1 and 2 are not supported".into());
        }
        if factors.len() == 1 {
            factors[0] = (1, 1);
        }
        let across = factors.iter().map(|f| f.0).max().unwrap_or(1);
        let down = factors.iter().map(|f| f.1).max().unwrap_or(1);
        let units = (
            self.width.div_ceil(8 * across),
            self.height.div_ceil(8 * down),
        );
        let blocks = factors.iter().map(|(h, v)| units.0 * h * units.1 * v);
        // Every block takes at least one bit.
        if blocks.sum::<usize>() / 8 > file {
            return Err("truncated JPEG: too short for its size".into());
        }
        for (c, (h, v)) in list.chunks_exact(3).zip(factors) {
            let blocks = (units.0 * h, units.1 * v);
            self.components.push(Component {
                id: c[0],
                across: h,
                down: v,
                quant: c[2] as usize & 3,
                factors: None,
                size: (
                    (self.width * h).div_ceil(across),
                    (self.height * v).div_ceil(down),
                ),
                blocks,
                coefficients: vec![0; blocks.0 * blocks.1 * 64],
                is_read: false,
            });
        }
        Ok(())
    }

    fn read_quants(&mut self, mut data: &[u8]) -> Result<(), String> {
        while let Some((&head, rest)) = data.split_first() {
            let wide = head >> 4 != 0;
            let size = if wide { 128 } else { 64 };
            let values = rest.get(..size).ok_or("truncated JPEG")?;
            let table = self.quants.get_mut(head as usize & 15);
            let table = table.ok_or("damaged JPEG: too many tables")?;
            *table = Some(std::array::from_fn(|i| match wide {
                true => u16::from_be_bytes([values[2 * i], values[2 * i + 1]]),
                false => values[i] as u16,
            }));
            data = &rest[size..];
        }
        Ok(())
    }

    fn read_codes(&mut self, mut data: &[u8]) -> Result<(), String> {
        while let Some((&head, rest)) = data.split_first() {
            let counts = rest.get(..16).ok_or("truncated JPEG")?;
            let total: usize = counts.iter().map(|&n| n as usize).sum();
            let symbols = rest.get(16..16 + total).ok_or("truncated JPEG")?;
            let tables = match head >> 4 {
                0 => &mut self.dc,
                1 => &mut self.ac,
                _ => return damaged("unknown kind of codes"),
            };
            let table = tables.get_mut(head as usize & 15);
            let table = table.ok_or("damaged JPEG: too many tables")?;
            *table = Some(Huffman::new(counts, symbols)?);
            data = &rest[16 + total..];
        }
        Ok(())
    }

    /// Reads the coefficients that follow `head` and returns the place of the next marker.
    fn read_scan(&mut self, head: &[u8], bytes: &[u8], at: usize) -> Result<usize, String> {
        let count = head.first().map_or(0, |&n| n as usize);
        if self.components.is_empty() || !(1..=self.components.len()).contains(&count) {
            return damaged("scan of unknown components");
        }
        let list = head.get(1..1 + 2 * count).ok_or("truncated JPEG")?;
        let end = head.get(1 + 2 * count..4 + 2 * count);
        let end = end.ok_or("truncated JPEG")?;
        let mut band = Band {
            from: end[0] as usize,
            to: end[1] as usize,
            refines: end[2] >> 4 != 0,
            shift: end[2] as u32 & 15,
        };
        if !self.progressive {
            (band.from, band.to, band.refines, band.shift) = (0, 63, false, 0);
        }
        let is_dc = band.from == 0 && (band.to == 0 || !self.progressive);
        let is_ac = band.from > 0 && band.from <= band.to && band.to < 64 && count == 1;
        if band.shift > 13 || !(is_dc || is_ac) {
            return damaged("unknown kind of scan");
        }
        let mut wanted: Vec<(usize, usize, usize)> = Vec::new();
        for c in list.chunks_exact(2) {
            let found = self.components.iter().position(|k| k.id == c[0]);
            let found = found.filter(|i| wanted.iter().all(|(k, ..)| k != i));
            let i = found.ok_or("damaged JPEG: scan of unknown components")?;
            wanted.push((i, c[1] as usize >> 4 & 3, c[1] as usize & 3));
            let part = &mut self.components[i];
            part.factors = part.factors.or(self.quants[part.quant]);
        }

        let mut bits = Bits {
            data: bytes,
            pos: at,
            buffer: 0,
            count: 0,
            overrun: 0,
        };
        let first = &self.components[wanted[0].0];
        let alone = count == 1;
        let (columns, rows) = if alone {
            (first.size.0.div_ceil(8), first.size.1.div_ceil(8))
        } else {
            (first.blocks.0 / first.across, first.blocks.1 / first.down)
        };
        let (mut last, mut skip) = ([0i32; 4], 0u32);
        for unit in 0..columns * rows {
            if self.restart > 0 && unit > 0 && unit.is_multiple_of(self.restart) {
                bits.restart((unit / self.restart - 1) as u32)?;
                (last, skip) = ([0; 4], 0);
            }
            let (x, y) = (unit % columns, unit / columns);
            for (k, &(i, dc, ac)) in wanted.iter().enumerate() {
                let c = &mut self.components[i];
                let (across, down) = if alone { (1, 1) } else { (c.across, c.down) };
                for part in 0..across * down {
                    let column = x * across + part % across;
                    let row = y * down + part / across;
                    let start = (row * c.blocks.0 + column) * 64;
                    let block = &mut c.coefficients[start..start + 64];
                    if band.from == 0 {
                        if band.refines {
                            block[0] |= (bits.take(1) << band.shift) as i16;
                        } else {
                            let table = self.dc[dc].as_ref().ok_or("damaged JPEG: no codes")?;
                            let size = bits.symbol(table)? as u32;
                            if size > 15 {
                                return damaged("number too large");
                            }
                            last[k] = last[k].wrapping_add(bits.signed(size));
                            block[0] = (last[k] << band.shift) as i16;
                        }
                    }
                    if band.to > 0 {
                        let table = self.ac[ac].as_ref().ok_or("damaged JPEG: no codes")?;
                        if band.refines {
                            refine(&mut bits, table, &band, &mut skip, block)?;
                        } else {
                            read_band(&mut bits, table, &band, &mut skip, block)?;
                        }
                    }
                }
                c.is_read |= band.from == 0;
            }
            if bits.is_past_end() {
                return Err("truncated JPEG".into());
            }
        }
        // Only the bits that fill up the last byte may be left.
        bits.refill();
        Ok(bits.pos)
    }

    fn picture(&self) -> Result<ImageData, String> {
        let mut planes = Vec::new();
        for c in &self.components {
            let factors = c.factors.as_ref();
            planes.push(c.samples(factors.ok_or("damaged JPEG: no quantisation")?));
        }
        let (width, height) = (self.width, self.height);
        let mut rgba = vec![255; width * height * 4];
        let ids: Vec<_> = self.components.iter().map(|c| c.id).collect();
        let is_rgb = self.transform == Some(0) || (self.transform.is_none() && ids == *b"RGB");
        let across = self.components.iter().map(|c| c.across).max().unwrap_or(1);
        let down = self.components.iter().map(|c| c.down).max().unwrap_or(1);
        let mut lines = vec![vec![0u8; width]; planes.len()];
        for (y, out) in rgba.chunks_exact_mut(width * 4).enumerate() {
            for ((c, plane), line) in self.components.iter().zip(&planes).zip(&mut lines) {
                c.stretch(plane, y, across / c.across, down / c.down, line);
            }
            if let [luma, blue, red] = &lines[..] {
                for (((out, &y), &b), &r) in out.chunks_exact_mut(4).zip(luma).zip(blue).zip(red) {
                    let color = if is_rgb { [y, b, r] } else { from_ycc(y, b, r) };
                    out[..3].copy_from_slice(&color);
                }
            } else {
                for (out, &y) in out.chunks_exact_mut(4).zip(&lines[0]) {
                    out[..3].fill(y);
                }
            }
        }
        Ok(ImageData {
            width: width as u32,
            height: height as u32,
            rgba,
        })
    }
}

/// Coefficients of a block that nothing is known of yet. `skip` is the number of blocks without any.
fn read_band(
    bits: &mut Bits,
    table: &Huffman,
    band: &Band,
    skip: &mut u32,
    block: &mut [i16],
) -> Result<(), String> {
    if *skip > 0 {
        *skip -= 1;
        return Ok(());
    }
    let mut k = band.from.max(1);
    while k <= band.to {
        let symbol = bits.symbol(table)?;
        let (run, size) = (symbol as usize >> 4, symbol as u32 & 15);
        if size == 0 {
            if run < 15 {
                *skip = (1 << run) - 1 + bits.take(run as u32);
                return Ok(());
            }
            k += 16;
            continue;
        }
        k += run;
        if k > band.to {
            return damaged("too many coefficients");
        }
        block[ZIGZAG[k]] = (bits.signed(size) << band.shift) as i16;
        k += 1;
    }
    Ok(())
}

/// One more bit for the coefficients that are known, and new ones between them.
fn refine(
    bits: &mut Bits,
    table: &Huffman,
    band: &Band,
    skip: &mut u32,
    block: &mut [i16],
) -> Result<(), String> {
    let bit = 1i16 << band.shift;
    let more = |bits: &mut Bits, value: &mut i16| {
        if bits.take(1) == 1 && *value & bit == 0 {
            *value = value.wrapping_add(if *value > 0 { bit } else { -bit });
        }
    };
    let mut k = band.from;
    if *skip == 0 {
        while k <= band.to {
            let symbol = bits.symbol(table)?;
            let (mut run, size) = (symbol as u32 >> 4, symbol & 15);
            let mut fresh = 0;
            match size {
                0 if run < 15 => {
                    *skip = (1 << run) + bits.take(run);
                    break;
                }
                0 => {}
                1 => fresh = if bits.take(1) == 1 { bit } else { -bit },
                _ => return damaged("too large a step"),
            }
            while k <= band.to {
                let value = &mut block[ZIGZAG[k]];
                k += 1;
                if *value != 0 {
                    more(bits, value);
                } else if run == 0 {
                    *value = fresh;
                    break;
                } else {
                    run -= 1;
                }
            }
        }
    }
    if *skip > 0 {
        for &at in &ZIGZAG[k..=band.to] {
            if block[at] != 0 {
                more(bits, &mut block[at]);
            }
        }
        *skip -= 1;
    }
    Ok(())
}

impl Component {
    fn samples(&self, quant: &[u16; 64]) -> Vec<u8> {
        let stride = self.blocks.0 * 8;
        let mut out = vec![0; stride * self.blocks.1 * 8];
        let mut factors = [0i64; 64];
        for (&at, &q) in ZIGZAG.iter().zip(quant) {
            factors[at] = q as i64;
        }
        for (i, block) in self.coefficients.chunks_exact(64).enumerate() {
            let (x, y) = (i % self.blocks.0, i / self.blocks.0);
            let block: &[i16; 64] = block.try_into().expect("64 coefficients");
            inverse_dct(block, &factors, &mut out[y * 8 * stride + x * 8..], stride);
        }
        out
    }

    /// Line `y` of the picture, where this component may have only every second column or row.
    /// New samples lie at a quarter between the two nearest ones.
    fn stretch(&self, plane: &[u8], y: usize, across: usize, down: usize, out: &mut [u8]) {
        let stride = self.blocks.0 * 8;
        let line = |y: usize| &plane[y * stride..y * stride + self.size.0];
        let near = line(y / down);
        if across == 1 && down == 1 {
            out.copy_from_slice(near);
            return;
        }
        let far = match y % down {
            _ if down == 1 => near,
            0 => line((y / down).saturating_sub(1)),
            _ => line((y / down + 1).min(self.size.1 - 1)),
        };
        if across == 1 {
            let round = 1 + (y % 2) as u16;
            for ((out, &a), &b) in out.iter_mut().zip(near).zip(far) {
                *out = ((3 * a as u16 + b as u16 + round) >> 2) as u8;
            }
            return;
        }
        let last = self.size.0 - 1;
        let (shift, rounds) = if down == 2 { (4, [8, 7]) } else { (2, [1, 2]) };
        let sum = |i: usize| match down {
            2 => 3 * near[i] as u16 + far[i] as u16,
            _ => near[i] as u16,
        };
        for (i, out) in out.chunks_mut(2).enumerate() {
            let here = 3 * sum(i);
            out[0] = ((here + sum(i.saturating_sub(1)) + rounds[0]) >> shift) as u8;
            if let Some(out) = out.get_mut(1) {
                *out = ((here + sum((i + 1).min(last)) + rounds[1]) >> shift) as u8;
            }
        }
    }
}

fn from_ycc(y: u8, blue: u8, red: u8) -> [u8; 3] {
    let (y, b, r) = (y as i32, blue as i32 - 128, red as i32 - 128);
    let add = |v: i32| (y + ((v + (1 << 15)) >> 16)).clamp(0, 255) as u8;
    [
        add(91_881 * r),
        add(-22_554 * b - 46_802 * r),
        add(116_130 * b),
    ]
}

/// Inverse cosine transform after Loeffler, Ligtenberg and Moschytz in whole numbers.
fn inverse_dct(block: &[i16; 64], factors: &[i64; 64], out: &mut [u8], stride: usize) {
    let sample = |v: i64| (v + 128).clamp(0, 255) as u8;
    if block[1..].iter().all(|&v| v == 0) {
        let value = sample((block[0] as i64 * factors[0] + 4) >> 3);
        for line in out.chunks_mut(stride).take(8) {
            line[..8].fill(value);
        }
        return;
    }
    let mut middle = [0i64; 64];
    for x in 0..8 {
        let column = std::array::from_fn(|i| block[i * 8 + x] as i64 * factors[i * 8 + x]);
        for (i, v) in transform(column, 11).into_iter().enumerate() {
            middle[i * 8 + x] = v;
        }
    }
    for (line, row) in out.chunks_mut(stride).zip(middle.chunks_exact(8)) {
        let row = std::array::from_fn(|i| row[i]);
        for (out, v) in line.iter_mut().zip(transform(row, 18)) {
            *out = sample(v);
        }
    }
}

/// Eight values at once, with 13 bits after the point and `shift` of them dropped again.
fn transform(v: [i64; 8], shift: u32) -> [i64; 8] {
    let z = (v[2] + v[6]) * 4433;
    let (a, b) = (z + v[2] * 6270, z - v[6] * 15137);
    let (sum, difference) = ((v[0] + v[4]) << 13, (v[0] - v[4]) << 13);
    let even = [sum + a, difference + b, difference - b, sum - a];

    let z = (v[7] + v[3] + v[5] + v[1]) * 9633;
    let (z3, z4) = (z - (v[7] + v[3]) * 16069, z - (v[5] + v[1]) * 3196);
    let (z1, z2) = ((v[7] + v[1]) * -7373, (v[5] + v[3]) * -20995);
    let odd = [
        v[1] * 12299 + z1 + z4,
        v[3] * 25172 + z2 + z3,
        v[5] * 16819 + z2 + z4,
        v[7] * 2446 + z1 + z3,
    ];
    let round = 1 << (shift - 1);
    std::array::from_fn(|i| match i {
        0..4 => (even[i] + odd[i] + round) >> shift,
        _ => (even[7 - i] - odd[7 - i] + round) >> shift,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One picture stored in several ways, each with the pixels that another reader got from it.
    macro_rules! fixture {
        ($name:literal) => {
            (
                $name,
                &include_bytes!(concat!("../tests/data/", $name, ".jpg"))[..],
                &include_bytes!(concat!("../tests/data/", $name, ".png"))[..],
            )
        };
    }

    fn read(bytes: &[u8]) -> Result<ImageData, String> {
        decode(bytes, 256, 1 << 20)
    }

    #[test]
    fn jpeg_baseline_and_progressive_match_reference_pixels() {
        for (name, jpeg, png) in [
            fixture!("baseline_444"),
            fixture!("baseline_422"),
            fixture!("baseline_420"),
            fixture!("baseline_440"),
            fixture!("progressive_420"),
            fixture!("progressive_444"),
            fixture!("restart_420"),
            fixture!("apart_420"),
            fixture!("rgb"),
            fixture!("grey"),
        ] {
            let got = read(jpeg).unwrap_or_else(|e| panic!("{name}: {e}"));
            let want = crate::png::decode(png, 256, 1 << 20).unwrap();
            assert_eq!((got.width, got.height), (want.width, want.height));
            let worst = got.rgba.iter().zip(&want.rgba).map(|(a, b)| a.abs_diff(*b));
            assert!(worst.max().unwrap() <= 2, "{name}");
        }
    }

    #[test]
    fn jpeg_unsupported_kinds_are_named() {
        let (_, good, _) = fixture!("baseline_420");
        let frame = good.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        let refused = |at: usize, value: u8, why: &str| {
            let mut bytes = good.to_vec();
            bytes[frame + at] = value;
            let error = read(&bytes).unwrap_err();
            assert!(error.contains(why), "{why}: {error}");
        };
        refused(1, 0xC9, "arithmetic");
        refused(1, 0xC3, "lossless");
        refused(4, 12, "12 bits");
        refused(9, 4, "CMYK");
        refused(9, 2, "2 components");
        refused(11, 0x41, "sampling");
        // The size is refused before the memory is asked for.
        refused(5, 0x40, "larger");
        let error = decode(good, 65_535, 1 << 40).map(|_| ());
        assert_eq!(error, Ok(()));
        let mut huge = good.to_vec();
        huge[frame + 5..frame + 9].fill(0xFF);
        let error = decode(&huge, 65_535, 1 << 40).unwrap_err();
        assert!(error.contains("too short"), "{error}");
        for cut in [1, 3, 30, good.len() / 2, good.len() - 2] {
            assert!(read(&good[..cut]).is_err(), "{cut}");
        }
    }

    #[test]
    fn jpeg_refining_the_smallest_number_is_no_overflow() {
        let (codes, mut block) = (Huffman::new(&[1; 16], &[0; 16]).unwrap(), [0i16; 64]);
        let band = Band {
            from: 1,
            to: 1,
            refines: true,
            shift: 0,
        };
        block[ZIGZAG[1]] = i16::MIN;
        let mut bits = Bits {
            data: &[0x7F; 16],
            pos: 0,
            buffer: 0,
            count: 0,
            overrun: 0,
        };
        assert!(refine(&mut bits, &codes, &band, &mut 0, &mut block).is_ok());
    }

    #[test]
    fn jpeg_scans_have_the_tables_they_began_with() {
        let (_, good, _) = fixture!("apart_420");
        let mut tables = vec![0xFF, 0xDB, 0, 132];
        for table in 0..2 {
            tables.push(table);
            tables.extend([1; 64]);
        }
        // Markers without a length may stand anywhere between scans.
        let lone = vec![0xFF, 0xD0, 0xFF, 0x01];
        let end = good.len() - 2;
        for more in [tables, lone] {
            let bytes = [&good[..end], &more, &good[end..]].concat();
            assert!(read(&bytes) == read(good));
        }
    }

    #[test]
    fn jpeg_with_broken_parts_is_refused() {
        let refused = |bytes: &[u8], why: &str| {
            let error = read(bytes).unwrap_err();
            assert!(error.contains(why), "{why}: {error}");
        };
        let (_, good, _) = fixture!("restart_420");
        let place = |kind: u8| good.windows(2).position(|w| w == [0xFF, kind]).unwrap();
        let with = |at: usize, value: u8| {
            let mut bytes = good.to_vec();
            bytes[at] = value;
            bytes
        };
        refused(&with(1, 0xD9), "not a JPEG");
        refused(&with(2, 0), "no marker");
        refused(&with(place(0xD1) + 1, 0xD3), "restart");
        // Three codes of one bit.
        let mut codes = good.to_vec();
        let counts = &mut codes[place(0xC4) + 5..][..16];
        *counts.iter_mut().find(|n| **n >= 3).unwrap() -= 3;
        counts[0] += 3;
        refused(&codes, "too many codes");
        let (frame, scan) = (place(0xC0), place(0xDA));
        let twice = [&good[..scan], &good[frame..]].concat();
        refused(&twice, "two pictures");
        refused(&[&good[..scan], &[0xFF, 0xD9]].concat(), "truncated");
        refused(b"\xFF\xD8\xFF\xD9", "truncated");
        // Every scan takes time, however short it is.
        let many = good[scan..good.len() - 2].repeat(MAX_SCANS as usize);
        let end = [0xFF, 0xD9];
        refused(&[&good[..good.len() - 2], &many, &end].concat(), "scans");
        // A scan that ends too early, although the file goes on.
        let (_, good, _) = fixture!("baseline_444");
        let half = &good[..good.len() / 2];
        refused(&[half, &end].concat(), "truncated");
    }
}
