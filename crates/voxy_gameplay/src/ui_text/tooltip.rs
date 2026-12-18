//! Measure the authored font once, then place that same shaped run inside a
//! high-contrast plate. Coordinates are physical pixels in the game viewport.
use super::{PreparedUiText, prepare_label, ui_run_options};
use crate::{
    GameplayError, SceneUiSnapshot, UiElement, UiElementSnapshot, UiText, UiTextAlign,
    UiTextVAlign, UiTooltipView,
};
use voxy_text::{TextFont, TextSpacing};

impl UiTooltipView {
    /// Shape and place a non-interactive overlay. Shrinking a window can leave
    /// less room than a single line. Omit the overlay in that case.
    ///
    /// # Errors
    /// Returns the font or shaping error for an invalid label.
    pub fn prepare(
        &self,
        viewport: [f32; 2],
        font: &TextFont,
    ) -> Result<Option<(SceneUiSnapshot, PreparedUiText)>, GameplayError> {
        let [width, height] = viewport;
        if !viewport.into_iter().chain(self.anchor).all(f32::is_finite)
            || width < 48.
            || height < 40.
        {
            return Ok(None);
        }
        let scale = (height / 800.).clamp(1., 2.).min(width / 48.);
        let margin = 4. * scale;
        let gap = 6. * scale;
        let source = UiText {
            content: self.text.clone(),
            font: self.font.clone(),
            size: 16. * scale,
            color: [0.92, 0.95, 0.98, 1.],
        };
        let content_width = (width - 24. * scale).min(384. * scale);
        let shaped = prepare_label(
            &source,
            source.size,
            font,
            ui_run_options(source.size, 1024),
            &[],
            content_width,
            TextSpacing::NONE,
        )?;
        let run = &shaped.run;
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for glyph in run.glyphs() {
            for axis in 0..2 {
                min[axis] = min[axis].min(glyph.origin[axis]);
                max[axis] = max[axis].max(glyph.origin[axis] + glyph.region.size[axis] as f32);
            }
        }
        if !min[0].is_finite() {
            return Ok(None);
        }
        let ink = [max[0] - min[0], max[1] - min[1]];
        let w = (ink[0].ceil() + 16. * scale).clamp(32. * scale, width - margin * 2.);
        let h = (ink[1].ceil() + 12. * scale).max(26. * scale);
        if h > height - 2. * margin {
            return Ok(None);
        }
        let [x, y, _, button_h] = self.anchor;
        let below = y + button_h + gap;
        let above = y - gap - h;
        let x = x.round().clamp(margin, (width - w - margin).max(margin));
        let bottom = height - h - margin;
        let y = if below > bottom && above >= margin {
            above
        } else {
            below
        };
        let rect = [x, y.round().clamp(margin, bottom.max(margin)), w, h];
        let align_offset = ((w - ink[0]) * 0.5 - min[0]).round();
        let valign_offset = ((h - ink[1]) * 0.5 - min[1]).round();
        let label = PreparedUiText {
            owner: self.owner,
            origin: [x + align_offset, rect[1] + valign_offset],
            align_offset,
            valign_offset,
            clip: rect,
            source: source.clone(),
            font_size: source.size,
            line_count: shaped.line_count,
            truncated: shaped.truncated,
            visible_text: shaped.visible_text.clone(),
            run: std::sync::Arc::clone(run),
        };
        let element = self.plate(rect, source);
        Ok(Some((
            SceneUiSnapshot {
                viewport,
                elements: vec![element],
            },
            label,
        )))
    }

    fn plate(&self, rect: [f32; 4], text: UiText) -> UiElementSnapshot {
        UiElementSnapshot {
            owner: self.owner,
            descriptor: UiElement {
                origin: [0.; 2],
                size: [1.; 2],
                color: [0.012, 0.022, 0.04, 0.97],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(text),
            },
            image: None,
            control: None,
            control_state: None,
            accessibility: None,
            text_input: None,
            text_input_placeholder_active: false,
            text_shadow: None,
            text_outline: None,
            text_spacing: None,
            text_best_fit: None,
            text_overflow: None,
            aspect_ratio_fitter: None,
            rich_text: None,
            text_align: UiTextAlign::Center,
            text_valign: UiTextVAlign::Center,
            rect,
            clip: Some(rect),
            scroll: [0.; 2],
            zoom: 1.,
            scrollable: false,
            enabled: true,
            group_alpha: 1.0,
            interactable: true,
            blocks_raycasts: true,
            selected: None,
        }
    }
}
