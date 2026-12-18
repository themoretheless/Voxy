//! One AccessKit character is one scalar, as in the game UI's cursor movement.
use super::{Owner, Target};
use accesskit::{Action, Node, NodeId, Role, TextPosition, TextSelection};
use voxy_gameplay::SceneUiRuntime;

// Word start offsets in AccessKit are bytes indexing the character-length array.
// Split long inputs without truncating text, words or a multibyte code point.
const CHUNK: usize = u8::MAX as usize;

pub(super) fn allocate(next: &mut u64) -> NodeId {
    *next = next.checked_add(1).expect("exhausted platform node IDs");
    NodeId(*next)
}

#[derive(Debug)]
pub struct Selection {
    text: Box<str>,
    anchor: usize,
    focus: usize,
}

impl Selection {
    /// Ignore a range held across an intervening edit. Selection offsets are
    /// byte offsets into the published accessibility value: for password
    /// fields that value is the masked display text, so map the range back to
    /// raw runtime bytes before applying it.
    pub fn apply(&self, ui: &mut SceneUiRuntime, owner: Owner) -> bool {
        if ui.text_value(owner) == Some(self.text.as_ref()) {
            return ui.set_text_selection(owner, self.anchor, self.focus);
        }
        if ui.text_input_display_value(owner).as_deref() != Some(self.text.as_ref()) {
            return false;
        }
        let (Some(anchor), Some(focus)) = (
            ui.text_input_raw_cursor(owner, self.anchor),
            ui.text_input_raw_cursor(owner, self.focus),
        ) else {
            return false;
        };
        ui.set_text_selection(owner, anchor, focus)
    }
}

impl Target {
    fn position(&self, offset: usize) -> TextPosition {
        let index = (offset / CHUNK).min(self.runs.len() - 1);
        TextPosition {
            node: self.runs[index],
            character_index: offset - index * CHUNK,
        }
    }

    pub(super) fn selection(&self, text: &str, range: TextSelection) -> Option<Selection> {
        let offset = |position: TextPosition| {
            let run = self.runs.iter().position(|id| *id == position.node)?;
            if position.character_index > CHUNK {
                return None;
            }
            let characters = run * CHUNK + position.character_index;
            text.char_indices()
                .map(|(i, _)| i)
                .chain([text.len()])
                .nth(characters)
        };
        Some(Selection {
            anchor: offset(range.anchor)?,
            focus: offset(range.focus)?,
            text: text.into(),
        })
    }

    pub(super) fn publish_text(
        &mut self,
        next: &mut u64,
        node: &mut Node,
        owner: Owner,
        runtime: Option<&SceneUiRuntime>,
        children: &mut Vec<(NodeId, Node)>,
    ) {
        if let Some(value) = runtime.and_then(|ui| ui.text_input_display_value(owner)) {
            // The published value is the display value (password fields are
            // masked, one `*` per raw scalar); it never leaks raw password text.
            node.set_value(value);
        }
        let text = node.value().unwrap_or_default();
        let mut bytes: Vec<_> = text.char_indices().map(|(index, _)| index).collect();
        bytes.push(text.len());
        let count = (bytes.len() - 1).div_ceil(CHUNK).max(1);
        self.runs.resize_with(count, || allocate(next));
        let mut space = true;
        for (index, &id) in self.runs.iter().enumerate() {
            let mut run = Node::new(Role::TextRun);
            let start = index * CHUNK;
            let end = (start + CHUNK).min(bytes.len() - 1);
            let part = &text[bytes[start]..bytes[end]];
            let mut lengths = Vec::with_capacity(end - start);
            let mut words = Vec::new();
            for (i, character) in part.chars().enumerate() {
                lengths.push(character.len_utf8() as u8);
                if space && !character.is_whitespace() {
                    words.push(i as u8);
                }
                space = character.is_whitespace();
            }
            run.set_value(part);
            run.set_character_lengths(lengths);
            run.set_word_starts(words);
            if index > 0 {
                run.set_previous_on_line(self.runs[index - 1]);
            }
            if let Some(&after) = self.runs.get(index + 1) {
                run.set_next_on_line(after);
            }
            children.push((id, run));
        }
        let cursor = runtime
            .and_then(|ui| ui.text_input_display_cursor(owner))
            .unwrap_or(text.len());
        let anchor = runtime
            .and_then(|ui| ui.text_input_display_selection(owner))
            .map_or(cursor, |(a, b)| if a == cursor { b } else { a });
        let pos = |index| self.position(bytes.binary_search(&index).unwrap_or(bytes.len() - 1));
        node.set_text_selection(TextSelection {
            anchor: pos(anchor),
            focus: pos(cursor),
        });
        node.set_children(self.runs.clone());
        if self.enabled {
            node.add_action(Action::SetTextSelection);
        }
    }
}
