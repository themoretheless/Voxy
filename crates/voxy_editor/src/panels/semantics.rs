//! Compact text ledger for the layout just submitted. Reuse storage across
//! layout builds, keep no extra strings for individual glyphs or frames.
use super::*;
use std::ops::Range;

#[derive(Default)]
pub(crate) struct Labels {
    text: String,
    spans: Vec<Span>,
}

struct Span {
    bytes: Range<usize>,
    origin: [f32; 2],
    width: f32,
    available: f32,
    shortened: bool,
}

impl Labels {
    pub(super) fn clear(&mut self) {
        self.text.clear();
        self.spans.clear();
    }

    pub(super) fn record(
        &mut self,
        text: &str,
        visible: usize,
        start: Vec2,
        end: f32,
        available: f32,
    ) {
        // The typography loop limits each entry to 128 UTF-8 characters.
        let offset = self.text.len();
        self.text.push_str(&text[..visible]);
        self.spans.push(Span {
            bytes: offset..self.text.len(),
            origin: start.to_array(),
            width: end - start.x,
            available,
            shortened: visible < text.len(),
        });
    }

    pub(crate) fn caption(&self, rect: [f32; 4]) -> Option<&str> {
        let [x, y, w, h] = rect;
        let label = self.spans.iter().rev().find(|s| {
            let [l, t] = s.origin;
            l >= x && l < x + w && t >= y && t < y + h && !s.bytes.is_empty()
        })?;
        Some(&self.text[label.bytes.clone()])
    }

    pub(crate) fn report(
        &self,
        panels: &Panels,
        query: &crate::ui_probe::Query,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let labels = self.spans.iter().enumerate().filter_map(|(index, s)| {
            let id = format!("label.{index}");
            if !query.accepts(&id) {
                return None;
            }
            let content = &self.text[s.bytes.clone()];
            let fallback = content
                .chars()
                .filter(|c| !panels.glyphs.contains_key(c))
                .collect::<String>();
            Some(serde_json::json!({
                "id":id,"text":content,"baseline":s.origin,"width":s.width,
                "maxWidth":s.available,"clipped":s.shortened,
                "ellipsis":content.ends_with('…'),"fallbackCharacters":fallback,
            }))
        });
        crate::ui_probe::page(labels, query)
    }
}

impl Panels {
    pub(crate) fn targets(&self) -> &[voxy_ui::HitRegion] {
        self.pointer.regions()
    }

    pub(crate) fn target_at(&self, point: [f32; 2]) -> Option<voxy_ui::HitRegion> {
        self.pointer.hit_at(point)
    }
}
