//! View selection and pointer mapping helpers moved out of the draw module.
use crate::*;

impl App {
    pub(crate) fn split_views(&self) -> bool {
        self.secondary_camera.is_some() && self.play.playing.is_none() && !self.standalone
    }

    pub(crate) fn activate_view(&mut self, view: u8) -> Result<(), Box<dyn std::error::Error>> {
        if view != self.active_view && self.split_views() {
            self.finish_drag(false)?;
            self.camera_drag = None;
            if let Some(other) = &mut self.secondary_camera {
                std::mem::swap(&mut self.camera, other);
            }
            self.active_view = view;
            self.update_edit_title();
        }
        Ok(())
    }

    pub(crate) fn view_pointer(
        &mut self,
        cursor: Vec2,
        size: Vec2,
    ) -> Result<Option<(Vec2, Vec2, Vec2)>, Box<dyn std::error::Error>> {
        if !self.split_views() || size.x < 2. {
            return Ok(Some((cursor, size, Vec2::ZERO)));
        }
        let regions = view_layout::regions([size.x as u32, size.y as u32], true);
        let Some((view, local, view_size)) = view_layout::hit(&regions, cursor) else {
            return Ok(None);
        };
        self.activate_view(view)?;
        Ok(Some((local, view_size, cursor - local)))
    }

    pub(crate) fn active_camera_size(&self, size: Vec2) -> Vec2 {
        if self.split_views() && size.x >= 2. {
            let left = (size.x * 0.5).floor();
            Vec2::new(
                if self.active_view == 0 {
                    left
                } else {
                    size.x - left
                },
                size.y,
            )
        } else {
            size
        }
    }

    pub(crate) fn cursor_in_viewport(&self, cursor: Vec2) -> bool {
        let Some(window) = &self.window else {
            return false;
        };
        let scale = window.scale_factor() as f32;
        let size = window.inner_size();
        let size = Vec2::new(size.width as f32, size.height as f32) / scale;
        let cursor = cursor / scale;
        let (left, right) = if self.editor_panels_visible() {
            panels::side_widths(size)
        } else {
            (0., 0.)
        };
        let top = if self.editor_panels_visible() {
            self.editor_toolbar_height(size)
        } else {
            0.
        };
        cursor.x >= left && cursor.x < size.x - right && cursor.y >= top && cursor.y < size.y
    }
}
