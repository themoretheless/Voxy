//! TrueType outlines. A font is somebody else's file: every place in it is checked before it is
//! read, and what makes no sense is an error or an empty glyph, never a panic.
use crate::font8x8;

const MAX_FONT_BYTES: usize = 16 * 1024 * 1024;
const MAX_POINTS: usize = 16_384;
const MAX_PARTS: usize = 64;
const MAX_DEPTH: usize = 8;

/// A point of an outline in font units, y up. Off-curve points steer a quadratic curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlinePoint {
    pub x: f32,
    pub y: f32,
    pub on: bool,
}

/// Closed contours one after another; `ends` has the place behind the last point of each.
#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub points: Vec<OutlinePoint>,
    pub ends: Vec<usize>,
}

/// Where the tables of a TrueType file are.
#[derive(Clone, Debug)]
struct Tables {
    bytes: Vec<u8>,
    glyf: (usize, usize),
    loca: (usize, usize),
    hmtx: (usize, usize),
    cmap: usize,
    cmap_format: u16,
    kern: Option<(usize, usize)>,
    long_loca: bool,
    glyphs: u16,
    metrics: u16,
}

/// One font: a TrueType file, or the built-in bitmap one with a square for every pixel.
#[derive(Clone, Debug)]
pub struct Font {
    units: f32,
    tables: Option<Tables>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let two = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([two[0], two[1]]))
}

fn i16_at(bytes: &[u8], at: usize) -> Option<i16> {
    u16_at(bytes, at).map(|v| v as i16)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([four[0], four[1], four[2], four[3]]))
}

impl Font {
    /// The font of the editor. A pixel of it is a tenth of the size, which makes its capitals as
    /// high as those of an ordinary font.
    pub fn builtin() -> Self {
        Self {
            units: 10.0,
            tables: None,
        }
    }

    pub fn parse(bytes: Vec<u8>) -> Result<Self, String> {
        if bytes.len() > MAX_FONT_BYTES {
            return Err(format!("font: {} bytes are too many", bytes.len()));
        }
        match bytes.get(..4) {
            Some([0, 1, 0, 0] | b"true") => {}
            Some(b"OTTO") => return Err("font: PostScript outlines are not supported".into()),
            Some(b"ttcf") => return Err("font: collections are not supported".into()),
            _ => return Err("font: not a TrueType file".into()),
        }
        let count = u16_at(&bytes, 4).ok_or("font: cut off")?;
        let mut found = [None; 8];
        const NAMES: [&[u8; 4]; 8] = [
            b"head", b"maxp", b"cmap", b"loca", b"glyf", b"hhea", b"hmtx", b"kern",
        ];
        for i in 0..count as usize {
            let entry = 12 + i * 16;
            let tag = bytes.get(entry..entry + 4).ok_or("font: cut off")?;
            let Some(slot) = NAMES.iter().position(|name| *name == tag) else {
                continue;
            };
            let start = u32_at(&bytes, entry + 8).ok_or("font: cut off")? as usize;
            let len = u32_at(&bytes, entry + 12).ok_or("font: cut off")? as usize;
            let end = start.checked_add(len).filter(|end| *end <= bytes.len());
            let end = end.ok_or_else(|| format!("font: table {} is cut off", names(tag)))?;
            found[slot] = Some((start, end));
        }
        let table = |slot: usize| {
            let name = names(NAMES[slot]);
            found[slot].ok_or_else(|| format!("font: no table {name}"))
        };
        let (head, maxp, hhea) = (table(0)?.0, table(1)?.0, table(5)?.0);
        let units = u16_at(&bytes, head + 18).ok_or("font: head is cut off")?;
        if !(16..=16_384).contains(&units) {
            return Err(format!("font: {units} units per em"));
        }
        let long_loca = u16_at(&bytes, head + 50).ok_or("font: head is cut off")? != 0;
        let glyphs = u16_at(&bytes, maxp + 4).ok_or("font: maxp is cut off")?;
        let metrics = u16_at(&bytes, hhea + 34).ok_or("font: hhea is cut off")?;
        if glyphs == 0 || metrics == 0 {
            return Err("font: has no glyphs".into());
        }
        let (cmap, cmap_format) = find_cmap(&bytes, table(2)?).ok_or("font: no Unicode cmap")?;
        let kern = found[7].and_then(|range| find_kern(&bytes, range));
        Ok(Self {
            units: f32::from(units),
            tables: Some(Tables {
                glyf: table(4)?,
                loca: table(3)?,
                hmtx: table(6)?,
                cmap,
                cmap_format,
                kern,
                long_loca,
                glyphs,
                metrics,
                bytes,
            }),
        })
    }

    pub fn units_per_em(&self) -> f32 {
        self.units
    }

    /// The glyph of a character, unless the font has none.
    pub fn glyph(&self, ch: char) -> Option<u16> {
        let Some(t) = &self.tables else {
            return font8x8::glyph_index(ch).map(|i| i as u16);
        };
        let glyph = match t.cmap_format {
            12 => t.long_cmap(ch as u32),
            _ => t.short_cmap(ch as u32),
        };
        glyph.filter(|g| *g != 0 && *g < t.glyphs)
    }

    /// How far the next glyph is, in font units.
    pub fn advance(&self, glyph: u16) -> f32 {
        let Some(t) = &self.tables else {
            return font8x8::GLYPH_SIZE as f32;
        };
        let at = t.hmtx.0 + glyph.min(t.metrics - 1) as usize * 4;
        let known = (at < t.hmtx.1).then(|| u16_at(&t.bytes, at)).flatten();
        f32::from(known.unwrap_or(0))
    }

    /// What to add between two glyphs, in font units.
    pub fn kerning(&self, left: u16, right: u16) -> f32 {
        let kern = self.tables.as_ref().and_then(|t| t.kerning(left, right));
        f32::from(kern.unwrap_or(0))
    }

    /// Lowest and highest y of a glyph as the font tells it; none for a space.
    pub fn vertical(&self, glyph: u16) -> Option<(f32, f32)> {
        let Some(t) = &self.tables else {
            let rows = font8x8::glyph_rows(glyph as usize);
            let top = rows.iter().position(|r| *r != 0)?;
            let bottom = rows.iter().rposition(|r| *r != 0)?;
            return Some((6.0 - bottom as f32, 7.0 - top as f32));
        };
        let (start, _) = t.glyph_range(glyph)?;
        let low = i16_at(&t.bytes, start + 4)?;
        let high = i16_at(&t.bytes, start + 8)?;
        (low < high).then_some((f32::from(low), f32::from(high)))
    }

    /// The contours of a glyph. A space has none.
    pub fn outline(&self, glyph: u16) -> Result<Outline, String> {
        let mut outline = Outline::default();
        match &self.tables {
            None => bitmap_outline(glyph, &mut outline),
            Some(t) => {
                let mut parts = MAX_PARTS;
                t.add_glyph(glyph, 0, &mut parts, &mut outline)
                    .ok_or_else(|| format!("font: glyph {glyph} is damaged"))?;
            }
        }
        Ok(outline)
    }
}

fn names(tag: &[u8]) -> String {
    String::from_utf8_lossy(tag).into_owned()
}

/// A rectangle for every run of pixels in a row.
fn bitmap_outline(glyph: u16, outline: &mut Outline) {
    for (row, bits) in font8x8::glyph_rows(glyph as usize).into_iter().enumerate() {
        let on = |x: u32| x < 8 && bits & (0x80 >> x) != 0;
        let mut x = 0;
        while x < 8 {
            let start = x;
            while on(x) {
                x += 1;
            }
            if x > start {
                let (l, r) = (start as f32, x as f32);
                let top = 7.0 - row as f32;
                for (x, y) in [(l, top), (r, top), (r, top - 1.0), (l, top - 1.0)] {
                    outline.points.push(OutlinePoint { x, y, on: true });
                }
                outline.ends.push(outline.points.len());
            }
            x += 1;
        }
    }
}

/// The best Unicode subtable: all planes first, then the basic one.
fn find_cmap(bytes: &[u8], (start, end): (usize, usize)) -> Option<(usize, u16)> {
    let count = u16_at(bytes, start + 2)?;
    let mut best: Option<(u16, usize)> = None;
    for i in 0..count as usize {
        let entry = start + 4 + i * 8;
        let (platform, encoding) = (u16_at(bytes, entry)?, u16_at(bytes, entry + 2)?);
        let at = start.checked_add(u32_at(bytes, entry + 4)? as usize)?;
        if at >= end || !(platform == 0 || platform == 3 && [1, 10].contains(&encoding)) {
            continue;
        }
        let format = u16_at(bytes, at)?;
        if [4, 12].contains(&format) && best.is_none_or(|(f, _)| f < format) {
            best = Some((format, at));
        }
    }
    best.map(|(format, at)| (at, format))
}

/// The pairs of the first horizontal `kern` subtable of format 0 and how many there are.
fn find_kern(bytes: &[u8], (start, end): (usize, usize)) -> Option<(usize, usize)> {
    if u16_at(bytes, start)? != 0 {
        return None;
    }
    let mut at = start + 4;
    for _ in 0..u16_at(bytes, start + 2)? {
        let (len, coverage) = (u16_at(bytes, at + 2)?, u16_at(bytes, at + 4)?);
        // Horizontal, not a minimum, not across the line, format 0.
        if coverage & 0xff07 == 1 {
            let count = u16_at(bytes, at + 6)? as usize;
            let pairs = at + 14;
            return (pairs + count * 6 <= end).then_some((pairs, count));
        }
        at = at.checked_add(len as usize).filter(|at| *at < end)?;
    }
    None
}

impl Tables {
    fn long_cmap(&self, code: u32) -> Option<u16> {
        let bytes = &self.bytes;
        let (mut low, mut high) = (0, u32_at(bytes, self.cmap + 12)? as usize);
        while low < high {
            let mid = low + (high - low) / 2;
            let at = self.cmap.checked_add(16 + mid.checked_mul(12)?)?;
            // A place behind the file is behind every character.
            let Some(end) = u32_at(bytes, at + 4) else {
                high = mid;
                continue;
            };
            let start = u32_at(bytes, at)?;
            if code > end {
                low = mid + 1;
            } else if code < start {
                high = mid;
            } else {
                let glyph = u32_at(bytes, at + 8)?.checked_add(code - start)?;
                return u16::try_from(glyph).ok();
            }
        }
        None
    }

    fn short_cmap(&self, code: u32) -> Option<u16> {
        let code = u16::try_from(code).ok()?;
        let (bytes, at) = (&self.bytes, self.cmap);
        let segments = u16_at(bytes, at + 6)? as usize / 2;
        let (ends, starts) = (at + 14, at + 16 + segments * 2);
        let (deltas, ranges) = (starts + segments * 2, starts + segments * 4);
        let (mut low, mut high) = (0, segments);
        while low < high {
            let mid = (low + high) / 2;
            match u16_at(bytes, ends + mid * 2)? < code {
                true => low = mid + 1,
                false => high = mid,
            }
        }
        if low == segments || u16_at(bytes, starts + low * 2)? > code {
            return None;
        }
        let first = u16_at(bytes, starts + low * 2)?;
        let delta = u16_at(bytes, deltas + low * 2)?;
        let place = ranges + low * 2;
        match u16_at(bytes, place)? as usize {
            0 => Some(code.wrapping_add(delta)),
            range => match u16_at(bytes, place + range + (code - first) as usize * 2)? {
                0 => None,
                glyph => Some(glyph.wrapping_add(delta)),
            },
        }
    }

    fn kerning(&self, left: u16, right: u16) -> Option<i16> {
        let (pairs, count) = self.kern?;
        let wanted = u32::from(left) << 16 | u32::from(right);
        let (mut low, mut high) = (0, count);
        while low < high {
            let mid = (low + high) / 2;
            let pair = u32_at(&self.bytes, pairs + mid * 6)?;
            match pair.cmp(&wanted) {
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
                std::cmp::Ordering::Equal => return i16_at(&self.bytes, pairs + mid * 6 + 4),
            }
        }
        None
    }

    /// Where the bytes of a glyph are; none for an empty one.
    fn glyph_range(&self, glyph: u16) -> Option<(usize, usize)> {
        let place = |i: usize| -> Option<usize> {
            let size = if self.long_loca { 4 } else { 2 };
            let at = self.loca.0 + i * size;
            if at + size > self.loca.1 {
                return None;
            }
            match self.long_loca {
                true => u32_at(&self.bytes, at).map(|v| v as usize),
                false => u16_at(&self.bytes, at).map(|v| v as usize * 2),
            }
        };
        let (start, end) = (place(glyph as usize)?, place(glyph as usize + 1)?);
        let end = self.glyf.0.checked_add(end)?;
        let start = self.glyf.0.checked_add(start)?;
        (start < end && end <= self.glyf.1).then_some((start, end))
    }

    fn add_glyph(
        &self,
        glyph: u16,
        depth: usize,
        parts: &mut usize,
        out: &mut Outline,
    ) -> Option<()> {
        *parts = parts.checked_sub(1)?;
        if glyph >= self.glyphs || depth > MAX_DEPTH {
            return None;
        }
        let Some((start, end)) = self.glyph_range(glyph) else {
            return Some(());
        };
        let bytes = self.bytes.get(start..end)?;
        match i16_at(bytes, 0)? {
            contours @ 0.. => add_simple(bytes, contours as usize, out),
            _ => self.add_compound(bytes, depth, parts, out),
        }
    }

    fn add_compound(
        &self,
        bytes: &[u8],
        depth: usize,
        parts: &mut usize,
        out: &mut Outline,
    ) -> Option<()> {
        let own = out.points.len();
        let mut at = 10;
        loop {
            let (flags, glyph) = (u16_at(bytes, at)?, u16_at(bytes, at + 2)?);
            at += 4;
            let (a, b) = if flags & 1 != 0 {
                at += 4;
                (i16_at(bytes, at - 4)?, i16_at(bytes, at - 2)?)
            } else {
                let two = u16_at(bytes, at)?.to_be_bytes();
                at += 2;
                match flags & 2 != 0 {
                    true => (i16::from(two[0] as i8), i16::from(two[1] as i8)),
                    false => (i16::from(two[0]), i16::from(two[1])),
                }
            };
            let scale = |n: usize| -> Option<f32> {
                let v = i16_at(bytes, at + n * 2)?;
                Some(f32::from(v) / 16_384.0)
            };
            let (matrix, taken) = if flags & 0x08 != 0 {
                let s = scale(0)?;
                ([s, 0.0, 0.0, s], 2)
            } else if flags & 0x40 != 0 {
                ([scale(0)?, 0.0, 0.0, scale(1)?], 4)
            } else if flags & 0x80 != 0 {
                ([scale(0)?, scale(1)?, scale(2)?, scale(3)?], 8)
            } else {
                ([1.0, 0.0, 0.0, 1.0], 0)
            };
            at += taken;
            let first = out.points.len();
            self.add_glyph(glyph, depth + 1, parts, out)?;
            for p in &mut out.points[first..] {
                let [xx, xy, yx, yy] = matrix;
                (p.x, p.y) = (p.x * xx + p.y * yx, p.x * xy + p.y * yy);
            }
            let (dx, dy) = if flags & 2 != 0 {
                (f32::from(a), f32::from(b))
            } else {
                // Two points that shall meet: one of what is there, one of the new part.
                let there = out.points.get(own + usize::from(a as u16))?;
                let part = out.points.get(first + usize::from(b as u16))?;
                (there.x - part.x, there.y - part.y)
            };
            for p in &mut out.points[first..] {
                (p.x, p.y) = (p.x + dx, p.y + dy);
            }
            if flags & 0x20 == 0 {
                return Some(());
            }
        }
    }
}

fn add_simple(bytes: &[u8], contours: usize, out: &mut Outline) -> Option<()> {
    let base = out.points.len();
    let mut count = 0;
    for i in 0..contours {
        let end = u16_at(bytes, 10 + i * 2)? as usize + 1;
        if end <= count && i > 0 {
            return None;
        }
        count = end;
        out.ends.push(base + end);
    }
    if base + count > MAX_POINTS {
        return None;
    }
    let hints = u16_at(bytes, 10 + contours * 2)? as usize;
    let mut at = 12 + contours * 2 + hints;
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = *bytes.get(at)?;
        at += 1;
        flags.push(flag);
        if flag & 8 != 0 {
            let again = *bytes.get(at)? as usize;
            at += 1;
            let len = (flags.len() + again).min(count);
            flags.resize(len, flag);
        }
    }
    let mut axis = |short: u8, same: u8| -> Option<Vec<f32>> {
        let mut value = 0_i32;
        let mut all = Vec::with_capacity(count);
        for flag in &flags {
            value += match (flag & short != 0, flag & same != 0) {
                (true, positive) => {
                    at += 1;
                    let v = i32::from(*bytes.get(at - 1)?);
                    if positive { v } else { -v }
                }
                (false, true) => 0,
                (false, false) => {
                    at += 2;
                    i32::from(i16_at(bytes, at - 2)?)
                }
            };
            all.push(value as f32);
        }
        Some(all)
    };
    let xs = axis(2, 16)?;
    let ys = axis(4, 32)?;
    for ((x, y), flag) in xs.into_iter().zip(ys).zip(flags) {
        let on = flag & 1 != 0;
        out.points.push(OutlinePoint { x, y, on });
    }
    Some(())
}
