//! Scrollbar geometry shared by the standalone player and editor overlay.
//! Layout subtracts the offset, so positive values reveal content right and down.
use crate::{SceneUiSnapshot, UiElement, UiElementSnapshot};
use voxy_scene::{NodeId, SceneGraph};

#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub viewport: [f32; 2],
}

impl Bounds {
    pub fn clamp(self, offset: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| offset[i].clamp(self.min[i], self.max[i]))
    }
}

/// Include the origin when a child starts beyond the viewport. A nested
/// element's contents are clipped by that element, not by the outer panel.
fn bounds_for(
    snapshot: &SceneUiSnapshot,
    graph: &SceneGraph,
    panel: &UiElementSnapshot,
) -> Option<Bounds> {
    let mut bounds = Bounds {
        min: [0.; 2],
        max: [0.; 2],
        viewport: [panel.rect[2], panel.rect[3]],
    };
    let mut found = false;
    for child in &snapshot.elements {
        if child.owner == panel.owner {
            continue;
        }
        let mut ancestor = graph.parent(child.owner).ok().flatten();
        while let Some(node) = ancestor {
            if node == panel.owner {
                found = true;
                for i in 0..2 {
                    let near = child.rect[i] - panel.rect[i] + panel.scroll[i];
                    bounds.min[i] = bounds.min[i].min(near).max(-1_000_000.);
                    bounds.max[i] = bounds.max[i]
                        .max(near + (child.rect[i + 2] - bounds.viewport[i]))
                        .min(1_000_000.);
                }
                break;
            }
            if graph.component::<UiElement>(node).ok().flatten().is_some() {
                break;
            }
            ancestor = graph.parent(node).ok().flatten();
        }
    }
    found.then_some(bounds)
}

pub(crate) fn scroll_bounds(
    snapshot: &SceneUiSnapshot,
    graph: &SceneGraph,
    owner: NodeId,
) -> Option<Bounds> {
    let panel = snapshot
        .elements
        .iter()
        .find(|e| e.owner == owner && e.scrollable)?;
    bounds_for(snapshot, graph, panel)
}

fn thumb_rect(start: f32, length: f32, content: f32, offset: f32) -> Option<(f32, f32)> {
    if !content.is_finite() || content <= length + 0.5 || !offset.is_finite() || length <= 0. {
        return None;
    }
    let thumb = (length * length / content).clamp(8.0_f32.min(length), length);
    let travel = length - thumb;
    let progress = (offset / (content - length)).clamp(0.0, 1.0);
    Some((start + progress * travel, thumb))
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Track {
    pub owner: NodeId,
    pub axis: usize,
    origin: f32,
    thumb_start: f32,
    thumb: f32,
    travel: f32,
    min: f32,
    span: f32,
    rect: [f32; 4],
}

impl Track {
    fn new(panel: &UiElementSnapshot, bounds: Bounds, axis: usize) -> Option<Self> {
        let clip = panel.clip?;
        let span = bounds.max[axis] - bounds.min[axis];
        let origin = clip[axis];
        let length = clip[axis + 2];
        let (thumb_start, thumb) = thumb_rect(
            origin,
            length,
            length + span,
            panel.scroll[axis] - bounds.min[axis],
        )?;
        let cross = 1 - axis;
        let mut rect = clip;
        rect[axis] = thumb_start;
        rect[axis + 2] = thumb;
        rect[cross] += (clip[cross + 2] - 6.).max(0.);
        rect[cross + 2] = clip[cross + 2].min(5.);
        Some(Self {
            owner: panel.owner,
            axis,
            origin,
            thumb_start,
            thumb,
            travel: length - thumb,
            min: bounds.min[axis],
            span,
            rect,
        })
    }

    pub fn thumb_hit(self, cursor: [f32; 2]) -> bool {
        (self.thumb_start..=self.thumb_start + self.thumb).contains(&cursor[self.axis])
    }

    pub fn offset_at(self, cursor: [f32; 2], grab: f32) -> f32 {
        let fraction = ((cursor[self.axis] - self.origin - grab) / self.travel).clamp(0., 1.);
        self.min + fraction * self.span
    }

    pub fn grab(self, cursor: [f32; 2]) -> f32 {
        cursor[self.axis] - self.thumb_start
    }

    pub fn centered(self, cursor: [f32; 2]) -> f32 {
        self.offset_at(cursor, self.thumb * 0.5)
    }
}

pub(crate) fn track_at(
    snapshot: &SceneUiSnapshot,
    graph: &SceneGraph,
    cursor: [f32; 2],
) -> Option<Track> {
    for panel in snapshot
        .elements
        .iter()
        .rev()
        .filter(|e| e.scrollable && e.raycast_target())
    {
        let Some(clip) = panel.clip else { continue };
        if !(0..2).all(|i| (clip[i]..=clip[i] + clip[i + 2]).contains(&cursor[i])) {
            continue;
        }
        let Some(bounds) = bounds_for(snapshot, graph, panel) else {
            continue;
        };
        for axis in [1, 0] {
            let cross = 1 - axis;
            if cursor[cross] >= clip[cross] + clip[cross + 2] - 6.
                && let Some(track) = Track::new(panel, bounds, axis)
                && track.travel > 0.
            {
                return Some(track);
            }
        }
    }
    None
}

/// Scrollbar input strips, topmost first. The corner belongs to the vertical
/// track. A semantic click must stay away from both the track and the thumb.
#[must_use]
pub fn scrollbar_input_rects(
    snapshot: &SceneUiSnapshot,
    graph: &SceneGraph,
) -> Vec<(NodeId, [f32; 4])> {
    let mut areas = Vec::new();
    for panel in snapshot
        .elements
        .iter()
        .rev()
        .filter(|e| e.scrollable && e.raycast_target())
    {
        let Some(clip) = panel.clip else { continue };
        let Some(bounds) = bounds_for(snapshot, graph, panel) else {
            continue;
        };
        for axis in [1, 0] {
            if Track::new(panel, bounds, axis).is_some_and(|t| t.travel > 0.) {
                let cross = 1 - axis;
                let mut area = clip;
                area[cross] = (clip[cross] + clip[cross + 2] - 6.).max(clip[cross]);
                area[cross + 2] = clip[cross] + clip[cross + 2] - area[cross];
                areas.push((panel.owner, area));
            }
        }
    }
    areas
}

/// Returns `(scroll owner, rect, color)` for every overflowing UI scroll axis.
#[must_use]
pub fn scrollbar_rects(
    snapshot: &SceneUiSnapshot,
    graph: &SceneGraph,
) -> Vec<(NodeId, [f32; 4], [f32; 4])> {
    let mut rects = Vec::new();
    for panel in snapshot
        .elements
        .iter()
        .filter(|e| e.scrollable && e.clip.is_some())
    {
        let Some(bounds) = bounds_for(snapshot, graph, panel) else {
            continue;
        };
        for axis in [1, 0] {
            if let Some(track) = Track::new(panel, bounds, axis) {
                rects.push((panel.owner, track.rect, [0.7, 0.75, 0.82, 0.6]));
            }
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn scroll_scene() -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [0.0, -100.0],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                child,
                crate::UiElement {
                    origin: [0.0, 0.0],
                    size: [2.0, 2.0],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn scrollbar_thumb_tracks_offset_and_content() {
        assert_eq!(thumb_rect(20.0, 100.0, 400.0, 0.0), Some((20.0, 25.0)));
        assert!((thumb_rect(20.0, 100.0, 400.0, 300.0).unwrap().0 - 95.0).abs() < 1e-5);
        assert_eq!(thumb_rect(20., 100., 400., -300.), Some((20., 25.)));
        assert!(thumb_rect(20.0, 100.0, 100.0, 0.0).is_none());
    }

    #[test]
    fn scroll_owner_receives_overflow_thumb() {
        let (scene, owner) = scroll_scene();
        let snapshot = crate::extract_scene_ui(&scene, [100.0, 100.0], 8).unwrap();
        let rects = scrollbar_rects(&snapshot, &scene);
        assert!(rects.iter().any(|(node, _, _)| *node == owner));
    }
}

#[cfg(test)]
mod interaction_tests;
