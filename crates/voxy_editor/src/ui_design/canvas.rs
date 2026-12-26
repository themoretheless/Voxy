//! Select only visible pixels in reverse painter order. Dragging changes a
//! guide in the editor until release. Saving, cancelling or moving the window
//! cannot serialize an intermediate position.
use super::*;

const HANDLE: f32 = 14.;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Canvas {
    pub rect: [f32; 4],
    pub moving: bool,
    pub free: bool,
    pub handle: bool,
}

#[derive(Debug)]
pub(crate) struct Drag {
    scene: voxy_scene::SceneId,
    owner: ObjectId,
    start: Vec2,
    viewport: Vec2,
    original: UiElement,
    proposed: UiElement,
    resize: bool,
    scale: f32,
}

fn contains([x, y, w, h]: [f32; 4], p: Vec2) -> bool {
    x <= p.x && y <= p.y && p.x < x + w && p.y < y + h
}

// The clip stores (right - left) and (bottom - top). Those subtractions
// can round a width or height by one ULP even for a fully visible button.
// Test the visible corner of the rectangle instead of comparing the widths.
fn grip([x, y, w, h]: [f32; 4], clip: Option<[f32; 4]>, scale: f32) -> Option<[f32; 4]> {
    let [l, t, cw, ch] = clip?;
    let side = HANDLE * scale;
    if cw.min(ch) < side || x + w > l + cw || y + h > t + ch {
        return None;
    }
    Some([l + cw - side, t + ch - side, side, side])
}

impl Drag {
    fn update(&mut self, point: Vec2) {
        let delta = point - self.start;
        self.proposed.clone_from(&self.original);
        if !delta.is_finite() || delta.length_squared() < (2. * self.scale).powi(2) {
            return;
        }
        let shift = delta / self.viewport;
        for axis in 0..2 {
            if self.resize {
                let max = (1. - self.original.origin[axis]).clamp(0.001, 2.);
                let min = (12. * self.scale / self.viewport[axis]).min(max);
                self.proposed.size[axis] = (self.original.size[axis] + shift[axis]).clamp(min, max);
            } else {
                let limit = 1. - self.original.size[axis];
                self.proposed.origin[axis] =
                    (self.original.origin[axis] + shift[axis]).clamp(limit.min(0.), limit.max(0.));
            }
        }
    }
}

impl App {
    pub(crate) fn ui_canvas(&self) -> Option<Canvas> {
        if !self.designing_ui() {
            return None;
        }
        let node = *self.instances.get(self.selected)?;
        let window = self.window.as_ref()?;
        let scale = window.scale_factor() as f32;
        let hud = self.window_hud_area();
        let layout = voxy_gameplay::extract_scene_ui(&self.scene, hud.size.to_array(), 128).ok()?;
        let el = layout.elements.iter().find(|el| el.owner == node)?;
        let mut rect = el.clip?;
        let drag = self
            .ui_drag
            .as_ref()
            .filter(|drag| self.object_ids.get(self.selected) == Some(&drag.owner));
        let moving = drag.is_some_and(|drag| drag.proposed != drag.original);
        if let Some(drag) = drag.filter(|_| moving) {
            let ui = &drag.proposed;
            rect = [
                ui.origin[0] * hud.size.x,
                ui.origin[1] * hud.size.y,
                ui.size[0] * hud.size.x,
                ui.size[1] * hud.size.y,
            ];
        }
        let free = self.scene.parent(node).ok()?.is_none();
        let handle = free
            && if moving {
                rect[2].min(rect[3]) >= HANDLE * scale
            } else {
                grip(el.rect, el.clip, scale).is_some()
            };
        Some(Canvas {
            rect: [
                (hud.origin + rect[0]) / scale,
                (hud.top + rect[1]) / scale,
                rect[2] / scale,
                rect[3] / scale,
            ],
            moving,
            free,
            handle,
        })
    }

    pub(crate) fn ui_canvas_hit(&self, cursor: Vec2, viewport: Vec2) -> Option<(usize, bool)> {
        let hud = self.hud_area(viewport);
        let p = hud.hit(cursor).map(Vec2::from_array)?;
        let layout = self
            .ui_live
            .focus_snapshot()
            .filter(|layout| self.ui_live.ready() && layout.viewport == hud.size.to_array())?;
        let scale = self.window.as_ref().map_or(1., |w| w.scale_factor() as f32);
        // The selected resize handle is painted above every game control.
        let handle = layout.elements.iter().find(|el| {
            self.instances.get(self.selected) == Some(&el.owner)
                && matches!(self.scene.parent(el.owner), Ok(None))
                && grip(el.rect, el.clip, scale).is_some_and(|r| contains(r, p))
        });
        let resize = handle.is_some();
        let el = handle.or_else(|| {
            layout
                .elements
                .iter()
                .rev()
                .find(|el| el.clip.is_some_and(|r| contains(r, p)))
        })?;
        let index = self.instances.iter().position(|&id| id == el.owner)?;
        Some((index, resize))
    }

    pub(crate) fn press_ui_canvas(&mut self, cursor: Vec2, viewport: Vec2) -> ResultOf {
        let Some((index, resize)) = self.ui_canvas_hit(cursor, viewport) else {
            return Ok(());
        };
        let hud = self.hud_area(viewport);
        let scale = self.window.as_ref().map_or(1., |w| w.scale_factor() as f32);
        let node = self.instances[index];
        self.select_only(index);
        self.panel_cache = None;
        self.update_edit_title();
        // Parent-relative elements can be positioned by layout and scroll.
        // Edit their stored percentages in the inspector instead.
        if self.scene.parent(node)?.is_some() {
            return Ok(());
        }
        let original = self
            .scene
            .component::<UiElement>(node)?
            .ok_or("UI element removed")?
            .clone();
        self.ui_drag = Some(Drag {
            scene: self.scene.identity(),
            owner: self.object_ids[index].clone(),
            start: cursor,
            viewport: hud.size,
            proposed: original.clone(),
            original,
            resize,
            scale,
        });
        Ok(())
    }

    pub(crate) fn preview_ui_drag(&mut self, point: Vec2) {
        if let Some(drag) = &mut self.ui_drag {
            drag.update(point);
            self.panel_cache = None;
        }
    }

    pub(crate) fn finish_ui_drag(&mut self, commit: bool) -> ResultOf {
        let Some(drag) = self.ui_drag.take() else {
            return Ok(());
        };
        self.panel_cache = None;
        if !commit || drag.proposed == drag.original {
            return Ok(());
        }
        if !self.designing_ui()
            || self.scene.identity() != drag.scene
            || self.object_ids.get(self.selected) != Some(&drag.owner)
        {
            return Err("UI selection changed during drag".into());
        }
        let mut doc = self.authoring_document()?;
        let obj = doc
            .objects
            .get_mut(self.selected)
            .ok_or("missing UI owner")?;
        if obj.id != drag.owner || obj.parent.is_some() || read(obj)? != drag.original {
            return Err("UI layout changed during drag".into());
        }
        insert(obj, ELEMENT, &drag.proposed)?;
        self.accept_ui_edit(doc, &drag.owner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_button_keeps_its_resize_grip_until_the_corner_is_clipped() {
        let x = 112.37497_f32;
        let y = 126.93332_f32;
        let w = 0.1375 * 786.;
        let h = 0.0666667 * 748.;
        let rect = [x, y, w, h];
        let clip = [x, y, (x + w) - x, (y + h) - y];
        assert_ne!(clip, rect);
        assert!(contains(
            grip(rect, Some(clip), 1.).unwrap(),
            Vec2::new(x + w - 5., y + h - 5.)
        ));
        assert_eq!(grip(rect, Some([x, y, w - 2., h]), 1.), None);
    }
    #[test]
    fn movement_and_resize_use_physical_pixels_and_preserve_the_authored_rect() {
        let scene = SceneGraph::new(2);
        let doc = SceneDocument {
            version: 1,
            objects: vec![],
        };
        let panel = widget(&doc, Widget::Panel, None).unwrap();
        let original = read(&panel).unwrap();
        let mut drag = Drag {
            scene: scene.identity(),
            owner: panel.id,
            start: Vec2::ZERO,
            viewport: Vec2::new(1200., 800.),
            scale: 2.,
            resize: false,
            original: original.clone(),
            proposed: original.clone(),
        };
        drag.update(Vec2::new(120., 80.));
        assert_eq!(drag.original, original);
        assert_eq!(
            drag.proposed.origin,
            [original.origin[0] + 0.1, original.origin[1] + 0.1]
        );
        drag.update(Vec2::new(1., 1.));
        assert_eq!(drag.proposed, original);
        drag.resize = true;
        drag.update(Vec2::new(-3000., -3000.));
        assert_eq!(drag.proposed.size, [24. / 1200., 24. / 800.]);
        drag.update(Vec2::new(12000., 8000.));
        assert_eq!(drag.proposed.origin, original.origin);
        assert_eq!(
            drag.proposed.size,
            [1. - original.origin[0], 1. - original.origin[1]]
        );
    }
}
