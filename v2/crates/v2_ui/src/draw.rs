use crate::font8x8::{GLYPH_SIZE, glyph_uv};
use v2_math::Color;

#[derive(Clone, Copy, Debug, Default)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiTexture {
    White,
    FontAtlas,
    /// Coverage of the glyphs of a `GlyphAtlas`.
    Glyphs,
    Viewport,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UiDrawBatch {
    pub texture: UiTexture,
    pub clip_rect: [u32; 4],
    pub index_start: u32,
    pub index_count: u32,
}

#[derive(Clone, Debug)]
pub struct UiDrawList {
    pub vertices: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<UiDrawBatch>,
    clip_stack: Vec<[u32; 4]>,
}

impl Default for UiDrawList {
    fn default() -> Self {
        Self::new(1280, 720)
    }
}

impl UiDrawList {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            batches: Vec::new(),
            clip_stack: vec![[0, 0, width.max(1), height.max(1)]],
        }
    }

    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let cur = self.current_clip();
        let x0 = (x.max(0.0) as u32).max(cur[0]);
        let y0 = (y.max(0.0) as u32).max(cur[1]);
        let x1 = ((x + w).max(0.0) as u32).min(cur[0] + cur[2]);
        let y1 = ((y + h).max(0.0) as u32).min(cur[1] + cur[3]);
        self.clip_stack
            .push([x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]);
    }

    /// Puts another list on top, moved by whole pixels and cut off like everything else here.
    pub fn append(&mut self, other: &Self, dx: f32, dy: f32) {
        for batch in &other.batches {
            let [x, y, w, h] = batch.clip_rect.map(|v| v as f32);
            self.push_clip(x + dx, y + dy, w, h);
            let clip_rect = self.current_clip();
            self.pop_clip();
            if clip_rect[2] == 0 || clip_rect[3] == 0 {
                continue;
            }
            let start = batch.index_start as usize;
            let index_start = self.indices.len() as u32;
            for quad in other.indices[start..start + batch.index_count as usize].chunks(6) {
                let (from, to) = (quad[0] as usize, self.vertices.len() as u32);
                self.vertices
                    .extend(other.vertices[from..from + 4].iter().map(|v| {
                        let pos = [v.pos[0] + dx, v.pos[1] + dy];
                        UiVertex { pos, ..*v }
                    }));
                self.indices.extend(quad.iter().map(|i| i - quad[0] + to));
            }
            self.batches.push(UiDrawBatch {
                clip_rect,
                index_start,
                ..*batch
            });
        }
    }

    pub fn pop_clip(&mut self) {
        if self.clip_stack.len() > 1 {
            self.clip_stack.pop();
        }
    }

    fn current_clip(&self) -> [u32; 4] {
        self.clip_stack.last().copied().unwrap_or_default()
    }

    /// Draws a part of a texture; `r` and `uv` are left, top, width, height and the four edges.
    pub fn push_quad(&mut self, texture: UiTexture, r: [f32; 4], uv: [f32; 4], color: Color) {
        let [x, y, w, h] = r;
        let clip = self.current_clip();
        if clip[2] == 0 || clip[3] == 0 {
            return;
        }
        let base = self.vertices.len() as u32;
        let col = color.to_rgba_array();
        self.vertices.push(UiVertex {
            pos: [x, y],
            uv: [uv[0], uv[1]],
            color: col,
        });
        self.vertices.push(UiVertex {
            pos: [x + w, y],
            uv: [uv[2], uv[1]],
            color: col,
        });
        self.vertices.push(UiVertex {
            pos: [x + w, y + h],
            uv: [uv[2], uv[3]],
            color: col,
        });
        self.vertices.push(UiVertex {
            pos: [x, y + h],
            uv: [uv[0], uv[3]],
            color: col,
        });

        let index_start = self.indices.len() as u32;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);

        if let Some(last) = self.batches.last_mut()
            && last.texture == texture
            && last.clip_rect == clip
        {
            last.index_count += 6;
        } else {
            self.batches.push(UiDrawBatch {
                texture,
                clip_rect: clip,
                index_start,
                index_count: 6,
            });
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.push_quad(UiTexture::White, [x, y, w, h], [0.0, 0.0, 1.0, 1.0], color);
    }

    pub fn rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, thick: f32, color: Color) {
        self.rect(x, y, w, thick, color);
        self.rect(x, y + h - thick, w, thick, color);
        self.rect(x, y + thick, thick, (h - thick * 2.0).max(0.0), color);
        self.rect(
            x + w - thick,
            y + thick,
            thick,
            (h - thick * 2.0).max(0.0),
            color,
        );
    }

    pub fn textured_rect(
        &mut self,
        texture: UiTexture,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Color,
    ) {
        self.push_quad(texture, [x, y, w, h], [0.0, 0.0, 1.0, 1.0], color);
    }

    pub fn text(&mut self, x: f32, y: f32, text: &str, scale: f32, color: Color) {
        let mut cx = x;
        let adv = (GLYPH_SIZE as f32) * scale;
        let mut cy = y;
        for ch in text.chars() {
            if ch == '\n' {
                cx = x;
                cy += adv * 1.3;
                continue;
            }
            if ch != ' ' {
                let uv = glyph_uv(ch);
                self.push_quad(UiTexture::FontAtlas, [cx, cy, adv, adv], uv, color);
            }
            cx += adv;
        }
    }

    pub fn text_width(text: &str, scale: f32) -> f32 {
        let max_len = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        max_len as f32 * (GLYPH_SIZE as f32) * scale
    }
}
