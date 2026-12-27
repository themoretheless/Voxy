//! Text of a game: TrueType fonts, drawn and packed once per glyph and size.
mod atlas;
mod font;
mod layout;
mod raster;

pub use atlas::{GlyphAtlas, GlyphKey, GlyphSlot, SUBPIXELS};
pub use font::{Font, Outline, OutlinePoint};
pub use layout::{
    Fonts, MAX_LINES, PlacedGlyph, TextLayout, TextStyle, layout_text, line_height, missing_letters,
};
pub use raster::{Coverage, rasterize};
