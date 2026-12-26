//! Checkpoint codecs for accepted text runs and font faces.
use super::*;

/// Immutable run data, including exact stored pixel positions and atlas bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRunCheckpoint {
    pub version: u32,
    pub atlas: crate::GlyphAtlasCheckpoint,
    pub glyphs: Vec<PlacedGlyphCheckpoint>,
    pub advance: [u32; 2],
    /// Per-line metrics of a mixed-size run. Empty for uniform runs (their
    /// geometry is recovered from glyph positions exactly as before).
    pub lines: Vec<TextLineMetricCheckpoint>,
    /// Row geometry of a multiline editable field run; `None` for every other
    /// run so legacy checkpoints stay byte-identical.
    pub editable: Option<EditableTextLayoutCheckpoint>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedGlyphCheckpoint {
    pub origin: [u32; 2],
    pub region_origin: [usize; 2],
    pub region_size: [usize; 2],
    pub cluster: u32,
    /// Zero-based line index for a mixed-size run, `None` for uniform runs.
    pub line: Option<u32>,
}
/// Bit-exact per-line metrics of a mixed-size run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLineMetricCheckpoint {
    pub baseline: u32,
    pub size: u32,
    pub height: u32,
}
/// Checkpoint of one multiline editable visual row (`top`/`height`/`advance`
/// and each boundary x are f32 bits; byte offsets are absolute source bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditableTextLineCheckpoint {
    pub start: usize,
    pub end: usize,
    pub newline: bool,
    pub top: u32,
    pub height: u32,
    pub advance: u32,
    pub boundaries: Vec<(usize, u32)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditableTextLayoutCheckpoint {
    pub lines: Vec<EditableTextLineCheckpoint>,
}
impl TextRun {
    pub fn checkpoint(&self) -> TextRunCheckpoint {
        let Self {
            atlas,
            glyphs,
            advance,
            spans: _,
            lines,
            editable,
        } = self;
        let mixed = !lines.is_empty();
        TextRunCheckpoint {
            version: 1,
            atlas: atlas.checkpoint(),
            advance: advance.map(f32::to_bits),
            glyphs: glyphs
                .iter()
                .map(|glyph| {
                    let PlacedGlyph {
                        region: GlyphRegion { origin, size },
                        origin: position,
                        cluster,
                        line,
                    } = glyph;
                    PlacedGlyphCheckpoint {
                        origin: position.map(f32::to_bits),
                        region_origin: *origin,
                        region_size: *size,
                        cluster: *cluster,
                        line: mixed.then_some(*line),
                    }
                })
                .collect(),
            lines: lines
                .iter()
                .map(|line| TextLineMetricCheckpoint {
                    baseline: line.baseline.to_bits(),
                    size: line.size.to_bits(),
                    height: line.height.to_bits(),
                })
                .collect(),
            editable: editable
                .as_ref()
                .map(|layout| EditableTextLayoutCheckpoint {
                    lines: layout
                        .lines
                        .iter()
                        .map(|line| EditableTextLineCheckpoint {
                            start: line.start,
                            end: line.end,
                            newline: line.newline,
                            top: line.top.to_bits(),
                            height: line.height.to_bits(),
                            advance: line.advance.to_bits(),
                            boundaries: line
                                .boundaries
                                .iter()
                                .map(|(byte, x)| (*byte, x.to_bits()))
                                .collect(),
                        })
                        .collect(),
                }),
        }
    }
}
impl TextRunCheckpoint {
    #[expect(
        clippy::too_many_lines,
        reason = "restores glyph/atlas data and validates the optional editable row geometry in one pass"
    )]
    pub fn prepare(&self, max_pixels: usize, max_glyphs: usize) -> Result<TextRun, TextError> {
        if self.glyphs.len() > max_glyphs {
            return Err(TextError::Capacity);
        }
        if self.version != 1
            || self
                .advance
                .map(f32::from_bits)
                .iter()
                .any(|v| !v.is_finite())
        {
            return Err(TextError::InvalidSize);
        }
        if self.lines.len() > 64 {
            return Err(TextError::Capacity);
        }
        let lines = self
            .lines
            .iter()
            .map(|line| {
                let baseline = f32::from_bits(line.baseline);
                let size = f32::from_bits(line.size);
                let height = f32::from_bits(line.height);
                if !baseline.is_finite()
                    || !size.is_finite()
                    || size <= 0.0
                    || !height.is_finite()
                    || height <= 0.0
                {
                    return Err(TextError::InvalidSize);
                }
                Ok(TextLineMetric {
                    baseline,
                    size,
                    height,
                })
            })
            .collect::<Result<Vec<_>, TextError>>()?;
        let mixed = !lines.is_empty();
        let atlas = self.atlas.prepare(max_pixels, max_glyphs)?;
        let dimensions = atlas.dimensions();
        let mut regions = std::collections::BTreeSet::new();
        let glyphs = self
            .glyphs
            .iter()
            .map(|glyph| {
                let origin = glyph.origin.map(f32::from_bits);
                if origin.iter().any(|v| !v.is_finite())
                    || (0..2).any(|k| {
                        glyph.region_origin[k] == 0
                            || glyph.region_size[k] == 0
                            || glyph.region_origin[k]
                                .checked_add(glyph.region_size[k])
                                .is_none_or(|end| end >= dimensions[k])
                    })
                {
                    return Err(TextError::InvalidBitmap);
                }
                let line = match (glyph.line, mixed) {
                    (Some(line), true) if (line as usize) < lines.len() => line,
                    (None, false) => 0,
                    _ => return Err(TextError::InvalidSize),
                };
                regions.insert((glyph.region_origin, glyph.region_size));
                Ok(PlacedGlyph {
                    origin,
                    region: GlyphRegion {
                        origin: glyph.region_origin,
                        size: glyph.region_size,
                    },
                    cluster: glyph.cluster,
                    line,
                })
            })
            .collect::<Result<Vec<_>, TextError>>()?;
        if regions.len() != self.atlas.entries {
            return Err(TextError::InvalidBitmap);
        }
        let editable = match &self.editable {
            None => None,
            Some(layout) => {
                if layout.lines.len() > 4096 {
                    return Err(TextError::Capacity);
                }
                let mut rows = Vec::with_capacity(layout.lines.len());
                for line in &layout.lines {
                    let top = f32::from_bits(line.top);
                    let height = f32::from_bits(line.height);
                    let advance = f32::from_bits(line.advance);
                    let boundaries = line
                        .boundaries
                        .iter()
                        .map(|(byte, x)| (*byte, f32::from_bits(*x)))
                        .collect::<Vec<_>>();
                    if line.start > line.end
                        || !top.is_finite()
                        || top < 0.0
                        || !height.is_finite()
                        || height <= 0.0
                        || !advance.is_finite()
                        || advance < 0.0
                        || boundaries.is_empty()
                        || boundaries.iter().any(|(byte, x)| {
                            *byte < line.start || *byte > line.end || !x.is_finite()
                        })
                        || boundaries.windows(2).any(|pair| pair[0].0 > pair[1].0)
                        || boundaries
                            .first()
                            .is_none_or(|(byte, _)| *byte != line.start)
                        || boundaries.last().is_none_or(|(byte, _)| *byte != line.end)
                        || rows
                            .last()
                            .is_some_and(|previous: &EditableTextLine| top < previous.top)
                    {
                        return Err(TextError::InvalidSize);
                    }
                    rows.push(EditableTextLine {
                        start: line.start,
                        end: line.end,
                        newline: line.newline,
                        top,
                        height,
                        advance,
                        boundaries,
                    });
                }
                Some(Box::new(EditableTextLayout { lines: rows }))
            }
        };
        Ok(TextRun {
            atlas,
            glyphs,
            advance: self.advance.map(f32::from_bits),
            // Accepted-run checkpoints restore glyph/atlas geometry only;
            // shaped pen spans (including omitted spaces) fall back to the
            // documented neighbouring-edge approximation.
            spans: Vec::new(),
            lines,
            editable,
        })
    }
}
/// Original face-zero source plus its raster admission policy. Accepted TextRuns
/// have independent records and are restored without re-shaping this font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextFontCheckpoint {
    pub version: u32,
    pub bytes: Vec<u8>,
    pub max_font_bytes: usize,
    pub max_glyph_pixels: usize,
    pub max_size: u32,
}
impl TextFont {
    pub fn checkpoint(&self) -> TextFontCheckpoint {
        let Self { shaper, raster } = self;
        // Parsed font tables are derived from the same immutable source bytes.
        // Every other raster owner field must receive an explicit save decision.
        let crate::RasterFont { font: _, limits } = raster;
        let FontLimits {
            max_font_bytes,
            max_glyph_pixels,
            max_size,
        } = *limits;
        TextFontCheckpoint {
            version: 1,
            bytes: shaper.checkpoint_bytes(),
            max_font_bytes,
            max_glyph_pixels,
            max_size: max_size.to_bits(),
        }
    }
}
impl TextFontCheckpoint {
    pub fn prepare(&self, limits: FontLimits) -> Result<TextFont, TextError> {
        let max_size = f32::from_bits(self.max_size);
        if !limits.max_size.is_finite() || limits.max_size <= 0. {
            return Err(TextError::InvalidSize);
        }
        if self.bytes.len() > limits.max_font_bytes
            || self.max_font_bytes > limits.max_font_bytes
            || self.max_glyph_pixels > limits.max_glyph_pixels
            || max_size > limits.max_size
        {
            return Err(TextError::Capacity);
        }
        if self.version != 1 {
            return Err(TextError::InvalidFont);
        }
        TextFont::parse(
            &self.bytes,
            FontLimits {
                max_font_bytes: self.max_font_bytes,
                max_glyph_pixels: self.max_glyph_pixels,
                max_size,
            },
        )
    }
}
