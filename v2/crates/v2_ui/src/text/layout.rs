//! Lines of text: which glyph of which font goes where.
use super::font::Font;
use std::collections::HashMap;

/// Lines that one text can have.
pub const MAX_LINES: usize = 16;
const ELLIPSIS: char = '…';

/// All fonts by name. The built-in one is always there and is asked last.
pub struct Fonts {
    fonts: Vec<Font>,
    names: HashMap<String, u32>,
    revision: u64,
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Fonts").field(&self.names).finish()
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            fonts: vec![Font::builtin()],
            names: HashMap::new(),
            revision: 0,
        }
    }
}

impl Fonts {
    /// Puts a font under a name, in place of the one that was there.
    pub fn set(&mut self, name: &str, font: Font) {
        // A new number, so that no glyph of the old one is taken for one of the new.
        self.names.insert(name.into(), self.fonts.len() as u32);
        self.fonts.push(font);
        self.revision += 1;
    }

    /// Forgets all names. The numbers of the fonts are not given again.
    pub fn clear(&mut self) {
        self.names.clear();
        self.revision += 1;
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub fn get(&self, id: u32) -> &Font {
        &self.fonts[id as usize]
    }

    /// Changes with every new font.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The fonts of a list like `a.ttf, b.ttf` that are there, and the built-in one.
    fn chain(&self, names: &str) -> Vec<u32> {
        let known = names.split(',').filter_map(|n| self.names.get(n.trim()));
        known.copied().chain([0]).collect()
    }
}

/// How a text is set. `width` is where it wraps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle<'a> {
    /// Names of fonts with commas between them; empty is the built-in one.
    pub font: &'a str,
    pub size: f32,
    pub width: f32,
    pub line_spacing: f32,
    /// Lines to show before the text is cut with an ellipsis; 0 is as many as there can be.
    pub max_lines: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub font: u32,
    pub glyph: u16,
    /// The pen on the baseline, from the top left of the text.
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLayout {
    pub glyphs: Vec<PlacedGlyph>,
    /// For each line the place behind its last glyph and its width.
    pub lines: Vec<(usize, f32)>,
    /// Width of the widest line.
    pub width: f32,
    /// Highest and lowest point of the glyphs, not of the line boxes.
    pub top: f32,
    pub bottom: f32,
    pub cut: bool,
}

/// Where the next letter goes, and the font and glyph before it.
type Pen = (f32, Option<(u32, u16)>);

struct Setter<'a> {
    fonts: &'a Fonts,
    chain: Vec<u32>,
    size: f32,
}

impl Setter<'_> {
    /// The first font of the chain with this letter. What none has is the built-in question mark.
    fn glyph(&self, ch: char) -> (u32, u16) {
        let found = |&id: &u32| self.fonts.get(id).glyph(ch).map(|g| (id, g));
        let missing = || (0, self.fonts.get(0).glyph('?').unwrap_or(0));
        self.chain.iter().find_map(found).unwrap_or_else(missing)
    }

    /// Sets a line from the left and returns its width.
    fn line(&self, text: &str, y: f32, out: &mut Vec<PlacedGlyph>) -> f32 {
        self.go_on((0.0, None), text, y, out).0
    }

    /// Sets more of a line.
    fn go_on(&self, pen: Pen, text: &str, y: f32, out: &mut Vec<PlacedGlyph>) -> Pen {
        let (mut x, mut last) = pen;
        for ch in text.chars() {
            let ch = if ch.is_control() { ' ' } else { ch };
            let (font, glyph) = self.glyph(ch);
            let face = self.fonts.get(font);
            let scale = self.size / face.units_per_em();
            if let Some((f, g)) = last
                && f == font
            {
                x += face.kerning(g, glyph) * scale;
            }
            if !ch.is_whitespace() {
                out.push(PlacedGlyph { font, glyph, x, y });
            }
            x += face.advance(glyph) * scale;
            last = Some((font, glyph));
        }
        (x, last)
    }

    fn width(&self, text: &str) -> f32 {
        self.line(text, 0.0, &mut Vec::new())
    }

    /// Fills lines word by word. A word that is too long for one sticks out.
    fn wrap(&self, text: &str, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut unseen = Vec::new();
        let mut after = |pen: Pen, word: &str| {
            unseen.clear();
            self.go_on(pen, word, 0.0, &mut unseen)
        };
        for paragraph in text.split('\n') {
            let (mut line, mut pen) = (String::new(), (0.0, None));
            for word in paragraph.split_whitespace() {
                // To the last bit as the line is drawn later.
                let space = after(pen, " ");
                let joined = after(space, word);
                if !line.is_empty() && joined.0 <= width {
                    line.push(' ');
                    pen = joined;
                } else {
                    if !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                    }
                    pen = after((0.0, None), word);
                }
                line.push_str(word);
                if lines.len() > MAX_LINES {
                    return lines;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// The longest beginning of a line that fits with an ellipsis after it.
    fn cut(&self, line: &str, width: f32) -> String {
        let short = |end: usize| format!("{}{ELLIPSIS}", line[..end].trim_end());
        let ends: Vec<usize> = line.char_indices().map(|(i, _)| i).collect();
        let fits = |end: &usize| self.width(&short(*end)) <= width;
        let count = ends.partition_point(fits).max(1);
        match fits(&line.len()) {
            true => short(line.len()),
            false => short(ends.get(count - 1).copied().unwrap_or(0)),
        }
    }
}

/// Size of a line box.
pub fn line_height(size: f32, line_spacing: f32) -> f32 {
    (size * 1.2).max(1.0) * line_spacing
}

/// Sets a text with its first baseline `size` below the top.
pub fn layout_text(fonts: &Fonts, text: &str, style: &TextStyle) -> TextLayout {
    let setter = Setter {
        fonts,
        chain: fonts.chain(style.font),
        size: style.size,
    };
    let mut out = TextLayout::default();
    let most = match style.max_lines as usize {
        0 => MAX_LINES,
        n => n.min(MAX_LINES),
    };
    // What fits on one line stays as it is, with all its spaces.
    let whole = !text.contains('\n') && setter.width(text) <= style.width;
    let mut lines = match whole {
        true => vec![text.to_owned()],
        false => setter.wrap(text, style.width),
    };
    let too_wide = |line: &String| setter.width(line) > style.width;
    let more = lines.len() > most;
    if more {
        lines.truncate(most);
        out.cut = true;
    }
    if style.max_lines > 0 {
        for line in lines.iter_mut().filter(|line| too_wide(line)) {
            *line = setter.cut(line, style.width);
            out.cut = true;
        }
    }
    if let Some(last) = lines.last_mut().filter(|l| more && !l.ends_with(ELLIPSIS)) {
        *last = setter.cut(last, style.width);
    }
    let height = line_height(style.size, style.line_spacing);
    for (i, line) in lines.iter().enumerate() {
        let y = style.size + i as f32 * height;
        let width = setter.line(line, y, &mut out.glyphs);
        out.width = out.width.max(width);
        out.lines.push((out.glyphs.len(), width));
    }
    (out.top, out.bottom) = (f32::INFINITY, f32::NEG_INFINITY);
    for g in &out.glyphs {
        let font = fonts.get(g.font);
        if let Some((low, high)) = font.vertical(g.glyph) {
            let scale = style.size / font.units_per_em();
            out.top = out.top.min(g.y - high * scale);
            out.bottom = out.bottom.max(g.y - low * scale);
        }
    }
    if out.top > out.bottom {
        (out.top, out.bottom) = (0.0, 0.0);
    }
    out
}

/// Letters of a text that neither the fonts of a list nor the built-in one have.
pub fn missing_letters(fonts: &Fonts, names: &str, text: &str) -> Vec<char> {
    let chain = fonts.chain(names);
    let has = |ch: char| chain.iter().any(|id| fonts.get(*id).glyph(ch).is_some());
    let mut missing: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    missing.sort_unstable();
    missing.dedup();
    missing.retain(|ch| !ch.is_control() && !has(*ch));
    missing
}
