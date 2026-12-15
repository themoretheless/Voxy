//! Lightweight source view. Highlighting is visual only. Cargo parses the file.
use super::super::view::{MINT, MUTED, TEXT};
use egui::{
    Align2, Color32, FontId, Frame, ScrollArea, TextEdit, Ui, UiBuilder,
    cache::{ComputerMut, FrameCache},
    pos2,
    text::{LayoutJob, TextFormat},
};

const KEYWORD: Color32 = Color32::from_rgb(210, 171, 255);
const STRING: Color32 = Color32::from_rgb(246, 195, 133);
const TYPE: Color32 = Color32::from_rgb(137, 203, 251);

#[derive(Default)]
struct Highlight;

fn quoted(text: &str) -> usize {
    let mut escaped = false;
    for (index, c) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return index + 1;
        }
    }
    text.len()
}

fn token(text: &str) -> (usize, Color32) {
    if text.starts_with("//") {
        return (text.find('\n').unwrap_or(text.len()), MUTED);
    }
    if let Some(comment) = text.strip_prefix("/*") {
        return (comment.find("*/").map_or(text.len(), |i| i + 4), MUTED);
    }
    if text.starts_with('"') {
        return (quoted(text), STRING);
    }
    let first = text.chars().next().expect("nonempty input");
    if first.is_alphanumeric() || first == '_' {
        let n = text
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(text.len());
        let color = match &text[..n] {
            "as" | "break" | "const" | "continue" | "crate" | "dyn" | "else" | "enum"
            | "extern" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop" | "match" | "mod"
            | "move" | "mut" | "pub" | "ref" | "return" | "self" | "static" | "struct"
            | "super" | "trait" | "type" | "unsafe" | "use" | "where" | "while" | "async"
            | "await" => KEYWORD,
            "true" | "false" => STRING,
            _ if first.is_uppercase() => TYPE,
            _ if first.is_ascii_digit() => STRING,
            _ if text[n..].starts_with(['(', '!']) => MINT,
            _ => TEXT,
        };
        (n, color)
    } else {
        (first.len_utf8(), TEXT)
    }
}

impl ComputerMut<&str, LayoutJob> for Highlight {
    fn compute(&mut self, text: &str) -> LayoutJob {
        let mut job = LayoutJob::default();
        let (mut start, mut i, mut current) = (0, 0, TEXT);
        let format = |color| TextFormat::simple(FontId::monospace(14.), color);
        if text.len() <= 64 * 1024 {
            while i < text.len() {
                let (n, color) = token(&text[i..]);
                if color != current {
                    if start < i {
                        job.append(&text[start..i], 0., format(current));
                    }
                    start = i;
                    current = color;
                }
                i += n;
            }
        }
        job.append(&text[start..], 0., format(current));
        job
    }
}

/// Stable widget id for one file buffer so cursor, selection and undo history
/// survive switching between files and the project can refocus the editor.
pub(super) fn text_id(editor_id: u64, rel: &str) -> egui::Id {
    egui::Id::new(("voxy-rust-source", editor_id, rel))
}

pub(super) fn edit(ui: &mut Ui, id: u64, rel: &str, text: &mut String, enabled: bool) -> bool {
    let size = ui.available_size();
    let response = ScrollArea::both()
        .id_salt(("code-scroll", id, rel))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut layout = |ui: &Ui, buf: &dyn egui::TextBuffer, _: f32| {
                let job = ui.ctx().memory_mut(|memory| {
                    memory
                        .caches
                        .cache::<FrameCache<LayoutJob, Highlight>>()
                        .get(buf.as_str())
                        .clone()
                });
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            let mut region = ui.max_rect();
            region.min.x += 61.;
            let mut pane = ui.new_child(UiBuilder::new().max_rect(region));
            let edit = TextEdit::multiline(text)
                .id(text_id(id, rel))
                .code_editor()
                .interactive(enabled)
                .frame(Frame::NONE)
                .margin(0.)
                .desired_width((size.x - 65.).max(100.))
                .desired_rows((size.y / 16.).ceil() as usize)
                .char_limit(super::source::MAX_SOURCE)
                .layouter(&mut layout)
                .show(&mut pane);
            let clip = ui.clip_rect();
            for (line, row) in edit.galley.rows.iter().enumerate() {
                let y = edit.galley_pos.y + row.pos.y;
                if y > clip.bottom() {
                    break;
                }
                if y + 22. > clip.top() {
                    ui.painter().text(
                        pos2(region.left() - 17., y),
                        Align2::RIGHT_TOP,
                        (line + 1).to_string(),
                        FontId::monospace(14.),
                        MUTED,
                    );
                }
            }
            ui.advance_cursor_after_rect(edit.response.rect);
            edit.response.changed()
        });
    response.inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlighting_preserves_utf8_boundaries_and_incomplete_source() {
        for sample in [
            r#"fn имя() { let v = "a\"//"; }"#,
            "/*x*/😀",
            "// Привет\n",
            "let s = \"",
            "/*",
            "",
        ] {
            let job = Highlight.compute(sample);
            assert_eq!(job.text, sample);
            let mut position = 0;
            for section in &job.sections {
                assert_eq!(section.byte_range.start.0, position);
                assert!(sample.is_char_boundary(section.byte_range.end.0));
                position = section.byte_range.end.0;
            }
            assert_eq!(position, sample.len());
        }
    }
}
