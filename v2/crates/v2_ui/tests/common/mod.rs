//! Makes small TrueType files.
#![allow(dead_code)]

/// Points of a contour: x, y and whether the point is on the curve.
pub type Contour = Vec<(i16, i16, bool)>;

pub enum Shape {
    Contours(Vec<Contour>),
    /// The bytes of a glyph as they are.
    Raw(Vec<u8>),
    /// Other glyphs with their offsets and scales, in 1/16384.
    Parts(Vec<(u16, i8, i8, Option<i16>)>),
}

pub struct TestGlyph {
    pub ch: Option<char>,
    pub advance: u16,
    pub shape: Shape,
}

pub struct TestFont {
    pub units: u16,
    pub glyphs: Vec<TestGlyph>,
    /// Left and right character, and what to add between them.
    pub kern: Vec<(char, char, i16)>,
    /// Format 12 for all characters instead of 4.
    pub long_cmap: bool,
    pub long_loca: bool,
}

pub fn square(x0: i16, y0: i16, x1: i16, y1: i16) -> Contour {
    vec![
        (x0, y0, true),
        (x0, y1, true),
        (x1, y1, true),
        (x1, y0, true),
    ]
}

pub fn block(ch: char, advance: u16, shape: Contour) -> TestGlyph {
    TestGlyph {
        ch: Some(ch),
        advance,
        shape: Shape::Contours(vec![shape]),
    }
}

impl TestFont {
    /// A block for every character, `advance` wide with a bit of room around it.
    pub fn blocks(chars: &str, advance: u16) -> Self {
        let glyph = |ch: char| match ch {
            ' ' => TestGlyph {
                ch: Some(' '),
                advance,
                shape: Shape::Contours(Vec::new()),
            },
            _ => block(ch, advance, square(50, 0, advance as i16 - 50, 700)),
        };
        Self {
            units: 1000,
            glyphs: chars.chars().map(glyph).collect(),
            kern: Vec::new(),
            long_cmap: false,
            long_loca: false,
        }
    }

    pub fn build(&self) -> Vec<u8> {
        // Glyph 0 is the one for missing characters.
        let id = |ch: char| {
            let at = self.glyphs.iter().position(|g| g.ch == Some(ch));
            at.expect("known character") as u16 + 1
        };
        let (mut glyf, mut loca, mut hmtx) = (Vec::new(), vec![0_u32, 0], Vec::new());
        put(&mut hmtx, &[500, 0]);
        for glyph in &self.glyphs {
            put(&mut hmtx, &[glyph.advance, 0]);
            write_glyph(&mut glyf, &glyph.shape);
            glyf.resize(glyf.len().next_multiple_of(4), 0);
            loca.push(glyf.len() as u32);
        }
        let count = self.glyphs.len() as u16 + 1;
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&self.units.to_be_bytes());
        head[51] = u8::from(self.long_loca);
        let mut maxp = vec![0, 1, 0, 0];
        put(&mut maxp, &[count]);
        let mut hhea = vec![0; 34];
        put(&mut hhea, &[count]);
        let loca: Vec<u8> = match self.long_loca {
            true => loca.iter().flat_map(|v| v.to_be_bytes()).collect(),
            false => loca
                .iter()
                .flat_map(|v| ((v / 2) as u16).to_be_bytes())
                .collect(),
        };
        let mut chars: Vec<char> = self.glyphs.iter().filter_map(|g| g.ch).collect();
        chars.sort();
        let cmap = match self.long_cmap {
            true => {
                let mut out = Vec::new();
                put(&mut out, &[0, 1, 3, 10, 0, 12, 12, 0]);
                put32(
                    &mut out,
                    &[16 + chars.len() as u32 * 12, 0, chars.len() as u32],
                );
                for &ch in &chars {
                    put32(&mut out, &[ch as u32, ch as u32, u32::from(id(ch))]);
                }
                out
            }
            false => {
                let n = chars.len() as u16 + 1;
                let mut out = Vec::new();
                put(
                    &mut out,
                    &[0, 1, 3, 1, 0, 12, 4, 16 + n * 8, 0, n * 2, 0, 0, 0],
                );
                let codes: Vec<u16> = chars.iter().map(|c| *c as u16).chain([0xffff]).collect();
                put(&mut out, &codes);
                put(&mut out, &[0]);
                put(&mut out, &codes);
                let delta = |c: &char| id(*c).wrapping_sub(*c as u16);
                put(
                    &mut out,
                    &chars.iter().map(delta).chain([1]).collect::<Vec<_>>(),
                );
                put(&mut out, &vec![0; n as usize]);
                out
            }
        };
        let mut pairs: Vec<_> = self.kern.iter().map(|k| (id(k.0), id(k.1), k.2)).collect();
        pairs.sort();
        let mut kern = Vec::new();
        let n = pairs.len() as u16;
        put(&mut kern, &[0, 1, 0, 14 + n * 6, 1, n, 0, 0, 0]);
        for (left, right, value) in pairs {
            put(&mut kern, &[left, right, value as u16]);
        }
        let tables: [(&[u8; 4], Vec<u8>); 8] = [
            (b"cmap", cmap),
            (b"glyf", glyf),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"kern", kern),
            (b"loca", loca),
            (b"maxp", maxp),
        ];
        let mut out = vec![0, 1, 0, 0];
        put(&mut out, &[tables.len() as u16, 0, 0, 0]);
        let mut at = 12 + tables.len() * 16;
        for (tag, table) in &tables {
            out.extend(*tag);
            put32(&mut out, &[0, at as u32, table.len() as u32]);
            at += table.len().next_multiple_of(4);
        }
        for (_, table) in &tables {
            out.extend(table);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    }
}

/// Where the entry of a table is in a file.
pub fn entry(font: &[u8], tag: &[u8; 4]) -> usize {
    let mut places = (12..font.len()).step_by(16);
    places.find(|at| font[*at..at + 4] == *tag).unwrap()
}

/// Where a table begins.
pub fn table(font: &[u8], tag: &[u8; 4]) -> usize {
    let at = entry(font, tag) + 8;
    u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize
}

fn put(out: &mut Vec<u8>, values: &[u16]) {
    out.extend(values.iter().flat_map(|v| v.to_be_bytes()));
}

fn put32(out: &mut Vec<u8>, values: &[u32]) {
    out.extend(values.iter().flat_map(|v| v.to_be_bytes()));
}

fn write_glyph(out: &mut Vec<u8>, shape: &Shape) {
    match shape {
        Shape::Raw(bytes) => out.extend(bytes),
        Shape::Contours(contours) if contours.is_empty() => {}
        Shape::Contours(contours) => {
            let points: Vec<_> = contours.iter().flatten().collect();
            let bounds = |pick: fn(&(i16, i16, bool)) -> i16| {
                let all = points.iter().map(|p| pick(p));
                (all.clone().min().unwrap(), all.max().unwrap())
            };
            let ((x0, x1), (y0, y1)) = (bounds(|p| p.0), bounds(|p| p.1));
            let head = [contours.len() as i16, x0, y0, x1, y1];
            put(out, &head.map(|v| v as u16));
            let mut end = 0;
            for contour in contours {
                end += contour.len() as u16;
                put(out, &[end - 1]);
            }
            put(out, &[0]);
            out.extend(points.iter().map(|p| u8::from(p.2)));
            for pick in [|p: &(i16, i16, bool)| p.0, |p: &(i16, i16, bool)| p.1] {
                let mut last = 0;
                for p in &points {
                    put(out, &[(pick(p) - last) as u16]);
                    last = pick(p);
                }
            }
        }
        Shape::Parts(parts) => {
            put(out, &[u16::MAX, 0, 0, 1000, 1000]);
            for (i, (glyph, x, y, scale)) in parts.iter().enumerate() {
                let more = if i + 1 < parts.len() { 0x20 } else { 0 };
                let scaled = if scale.is_some() { 8 } else { 0 };
                put(out, &[2 | more | scaled, *glyph]);
                out.extend([*x as u8, *y as u8]);
                if let Some(scale) = scale {
                    put(out, &[*scale as u16]);
                }
            }
        }
    }
}

/// Numbers that look random and are the same in every run.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}
