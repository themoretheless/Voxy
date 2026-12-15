//! Single-line inspector drafts reuse the same UTF-8 editing and clipboard
//! semantics as game text inputs. The scene changes only on successful commit.
use super::*;
use voxy_ui::TextInput;

#[derive(Debug, Clone)]
pub(crate) struct FieldEdit {
    owner: ObjectId,
    index: usize,
    original: String,
    input: TextInput,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Caret {
    pub position: usize,
    pub selection: Option<(usize, usize)>,
}

pub(crate) fn field_value(
    ui: &UiElement,
    hint: Option<&UiTooltip>,
    index: usize,
) -> ResultOf<String> {
    let text = || ui.text.as_ref().ok_or("element has no text");
    Ok(match index {
        0 | 1 => format!("{:.2}", ui.origin[index] * 100.),
        2 | 3 => format!("{:.2}", ui.size[index - 2] * 100.),
        4 => ui.layer.to_string(),
        5 => format!("{:.1}", ui.color[3] * 100.),
        6 => text()?.content.clone(),
        7 => text()?.size.to_string(),
        8 => ui.action.clone().unwrap_or_default(),
        9 => hint.map(|tip| tip.text.clone()).unwrap_or_default(),
        10 => text()?.font.clone(),
        _ => return Err("unknown UI field".into()),
    })
}

impl FieldEdit {
    fn key(&mut self, key: KeyCode, ctrl: bool, shift: bool, text: Option<&str>) -> ResultOf {
        let input = &mut self.input;
        match key {
            KeyCode::KeyA if ctrl => input.select_all(),
            KeyCode::KeyZ if ctrl && !shift => {
                input.undo();
            }
            KeyCode::KeyY | KeyCode::KeyZ if ctrl => {
                input.redo();
            }
            KeyCode::Home => input.home(shift),
            KeyCode::End => input.end(shift),
            KeyCode::ArrowLeft if ctrl => input.move_word_left(shift),
            KeyCode::ArrowRight if ctrl => input.move_word_right(shift),
            KeyCode::ArrowLeft => input.move_left(shift),
            KeyCode::ArrowRight => input.move_right(shift),
            KeyCode::Backspace if ctrl => {
                input.delete_word_left();
            }
            KeyCode::Backspace => {
                input.backspace();
            }
            KeyCode::Delete if ctrl => {
                input.delete_word_right();
            }
            KeyCode::Delete => {
                input.delete();
            }
            KeyCode::KeyX if ctrl => {
                input.cut();
            }
            _ if !ctrl || key == KeyCode::KeyV => {
                if let Some(text) = text.filter(|t| !t.chars().any(char::is_control)) {
                    if !matches!(self.index, 6 | 8 | 9 | 10)
                        && !text
                            .chars()
                            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
                    {
                        return Err("Enter a number".into());
                    }
                    input
                        .insert(text)
                        .map_err(|_| "Text exceeds the field limit")?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl App {
    pub(crate) fn begin_ui_field(&mut self, index: usize) -> ResultOf {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("Select a UI element")?;
        let element = self
            .scene
            .component::<UiElement>(node)?
            .ok_or("Select a UI element")?;
        let original = field_value(element, self.scene.component::<UiTooltip>(node)?, index)?;
        let mut input = TextInput::new(match index {
            6 => 4096,
            8 => 128,
            9 => 256,
            10 => 1024,
            _ => 32,
        });
        input
            .set_text(original.clone())
            .map_err(|_| "Text exceeds the field limit")?;
        input.select_all();
        self.field = Some((index, original.clone()));
        self.ui_field = Some(FieldEdit {
            owner: self.object_ids[self.selected].clone(),
            index,
            original,
            input,
        });
        self.panel_cache = None;
        Ok(())
    }

    pub(crate) fn ui_caret(&self) -> Option<Caret> {
        let draft = self.ui_field.as_ref()?;
        let (index, value) = self.field.as_ref()?;
        (self.designing_ui() && *index == draft.index && draft.input.text() == value).then(|| {
            Caret {
                position: draft.input.cursor(),
                selection: draft.input.selection(),
            }
        })
    }

    pub(crate) fn commit_ui_field(&mut self) -> ResultOf {
        let Some((index, text)) = self.field.as_ref() else {
            return Ok(());
        };
        let draft = self.ui_field.as_ref().ok_or("missing UI draft")?;
        if draft.index != *index || self.object_ids.get(self.selected) != Some(&draft.owner) {
            return Err("UI selection changed during editing".into());
        }
        // Re-submitting rounded coordinates would move an untouched element.
        if *text != draft.original {
            self.edit_ui_field(*index, &text.clone())?;
        }
        self.field = None;
        self.ui_field = None;
        Ok(())
    }

    fn tab_ui_field(&mut self, backwards: bool) -> ResultOf {
        let current = self.field.as_ref().ok_or("missing UI field")?.0;
        let fields: Vec<_> = self
            .panels
            .iter()
            .flat_map(|p| &p.regions)
            .filter_map(|(_, action)| {
                if let panels::Action::Field(index) = action {
                    Some(*index)
                } else {
                    None
                }
            })
            .collect();
        self.commit_ui_field()?;
        if let Some(i) = fields.iter().position(|f| *f == current) {
            let step = if backwards { fields.len() - 1 } else { 1 };
            self.begin_ui_field(fields[(i + step) % fields.len()])?;
        }
        Ok(())
    }

    /// Programmatic editing never reads the system clipboard or inherits
    /// keyboard modifiers. A rejected replacement preserves the old selection.
    pub(crate) fn replace_ui_draft(&mut self, value: &str) -> ResultOf {
        if value.chars().any(char::is_control) || self.ui_caret().is_none() {
            return Err("Select a single-line UI field first".into());
        }
        let mut edit = self.ui_field.clone().ok_or("missing UI draft")?;
        edit.input.select_all();
        if value.is_empty() {
            edit.input.delete();
        } else {
            edit.key(KeyCode::KeyV, true, false, Some(value))?;
        }
        self.field = Some((edit.index, edit.input.text().to_owned()));
        self.ui_field = Some(edit);
        self.panel_cache = None;
        Ok(())
    }

    pub(crate) fn ui_field_key(&mut self, key: KeyCode, text: Option<&str>) -> ResultOf {
        let ctrl = self.modifiers.control_key() || self.modifiers.super_key();
        let shift = self.modifiers.shift_key();
        match key {
            KeyCode::Escape => {
                self.field = None;
                self.ui_field = None;
                return Ok(());
            }
            KeyCode::Enter | KeyCode::NumpadEnter => return self.commit_ui_field(),
            KeyCode::Tab => return self.tab_ui_field(shift),
            _ => {}
        }
        let paste = if ctrl && key == KeyCode::KeyV {
            if self.window.is_some() {
                self.read_system_clipboard()
            } else {
                Some(self.text_clipboard.clone())
            }
        } else {
            None
        };
        let draft = self.ui_field.as_mut().ok_or("missing UI draft")?;
        let copy = if ctrl && matches!(key, KeyCode::KeyC | KeyCode::KeyX) {
            draft.input.selected_text().map(str::to_owned)
        } else {
            None
        };
        let input = if ctrl { paste.as_deref() } else { text };
        draft.key(key, ctrl, shift, input)?;
        self.field = Some((draft.index, draft.input.text().to_string()));
        self.panel_cache = None;
        if let Some(copy) = copy {
            if self.window.is_some() {
                self.write_system_clipboard(&copy);
            }
            self.text_clipboard = copy;
        }
        Ok(())
    }
}
