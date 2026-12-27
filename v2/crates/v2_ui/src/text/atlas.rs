//! One picture with the coverage of all glyphs on the screen, packed on shelves.
use super::font::Font;
use super::raster::rasterize;
use std::collections::HashMap;

const START_SIZE: u32 = 1024;
const MAX_SIZE: u32 = 4096;
/// Places between two pixels that a glyph can start at.
pub const SUBPIXELS: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GlyphKey {
    pub font: u32,
    pub glyph: u16,
    /// `f32::to_bits` of the size in pixels.
    pub size: u32,
    pub sub: u8,
}

/// Where a glyph is in the picture and where it goes from the pen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphSlot {
    pub left: i32,
    pub top: i32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

struct Shelf {
    y: u32,
    height: u32,
    used: u32,
}

pub struct GlyphAtlas {
    size: u32,
    pixels: Vec<u8>,
    shelves: Vec<Shelf>,
    slots: HashMap<GlyphKey, GlyphSlot>,
    /// Changed since the last upload: left, top, right, bottom.
    dirty: Option<[u32; 4]>,
    /// Goes up when slots that were handed out are no longer right.
    revision: u64,
    max_size: u32,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::with_size(START_SIZE, MAX_SIZE)
    }
}

impl GlyphAtlas {
    /// An atlas that starts and ends at other sizes than the usual ones.
    pub fn with_size(size: u32, max_size: u32) -> Self {
        Self {
            size,
            pixels: vec![0; (size * size) as usize],
            shelves: Vec::new(),
            slots: HashMap::new(),
            dirty: Some([0, 0, size, size]),
            revision: 0,
            max_size,
        }
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// What changed since the last call, for whoever keeps a copy on the graphics card.
    pub fn take_dirty(&mut self) -> Option<[u32; 4]> {
        self.dirty.take()
    }

    /// Asks for a full upload, for a new copy.
    pub fn mark_all(&mut self) {
        self.dirty = Some([0, 0, self.size, self.size]);
    }

    /// The place of a glyph, drawn now if it is new. None if it does not fit any more.
    pub fn slot(&mut self, key: GlyphKey, font: &Font) -> Option<GlyphSlot> {
        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }
        let scale = f32::from_bits(key.size) / font.units_per_em();
        let shift = f32::from(key.sub) / SUBPIXELS as f32;
        // A damaged glyph is an empty one; the font is asked about it once.
        let outline = font.outline(key.glyph).unwrap_or_default();
        let glyph = rasterize(&outline, scale, shift);
        let mut slot = GlyphSlot {
            left: glyph.left,
            top: glyph.top,
            width: glyph.width,
            height: glyph.height,
            ..GlyphSlot::default()
        };
        if glyph.width > 0 {
            (slot.x, slot.y) = self.place(glyph.width, glyph.height)?;
            let width = glyph.width as usize;
            for (row, line) in glyph.pixels.chunks(width).enumerate() {
                let at = (slot.y as usize + row) * self.size as usize + slot.x as usize;
                self.pixels[at..at + width].copy_from_slice(line);
            }
            let (right, bottom) = (slot.x + slot.width, slot.y + slot.height);
            let [l, t, r, b] = self.dirty.unwrap_or([slot.x, slot.y, right, bottom]);
            self.dirty = Some([l.min(slot.x), t.min(slot.y), r.max(right), b.max(bottom)]);
        }
        self.slots.insert(key, slot);
        Some(slot)
    }

    /// Room on the lowest shelf that is high enough and not much too high, or on a new one.
    /// One pixel stays free around everything.
    fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let size = self.size;
        let fits = |s: &&mut Shelf| {
            height <= s.height && s.height <= height + height / 3 + 4 && s.used + width < size
        };
        let shelf = self
            .shelves
            .iter_mut()
            .filter(fits)
            .min_by_key(|s| s.height);
        if let Some(shelf) = shelf {
            let x = shelf.used;
            shelf.used += width + 1;
            return Some((x, shelf.y));
        }
        let y = self.shelves.last().map_or(1, |s| s.y + s.height + 1);
        if y + height >= size || width + 2 > size {
            return None;
        }
        self.shelves.push(Shelf {
            y,
            height,
            used: width + 2,
        });
        Some((1, y))
    }

    /// Forgets all glyphs, in a picture of twice the side if `grow`. False if it cannot grow.
    pub fn restart(&mut self, grow: bool) -> bool {
        if grow && self.size >= self.max_size {
            return false;
        }
        let size = if grow { self.size * 2 } else { self.size };
        *self = Self {
            revision: self.revision + 1,
            ..Self::with_size(size, self.max_size)
        };
        true
    }
}
