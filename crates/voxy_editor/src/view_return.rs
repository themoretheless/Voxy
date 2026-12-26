//! Window-local state belongs to the editing session. A visited scene or
//! portable game save can have different indices and generational handles.
use crate::*;

#[derive(Debug)]
pub(crate) struct EditView {
    selection: Vec<ObjectId>,
    camera: EditorCamera,
    secondary: Option<EditorCamera>,
    scroll: usize,
}

impl App {
    pub(crate) fn capture_edit_view(&self) -> Option<EditView> {
        if self.standalone {
            return None;
        }
        let selection = std::iter::once(self.selected)
            .chain(self.extra_selected.iter().copied())
            .filter_map(|index| self.object_ids.get(index).cloned())
            .collect();
        Some(EditView {
            selection,
            camera: self.camera.clone(),
            secondary: self.secondary_camera.clone(),
            scroll: self.tree_scroll,
        })
    }

    pub(crate) fn restore_edit_view(&mut self) {
        if let Some(view) = self.edit_view.take() {
            self.select_object_ids(&view.selection);
            self.camera = view.camera;
            self.secondary_camera = view.secondary;
            self.tree_scroll = view.scroll;
            self.panel_cache = None;
        }
    }
}
