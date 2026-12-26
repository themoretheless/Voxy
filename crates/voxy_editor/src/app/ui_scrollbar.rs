//! Synthetic editor UI elements that paint scrollbar thumbs.
use voxy_gameplay::{SceneUiSnapshot, UiElement, UiElementSnapshot};
use voxy_scene::SceneGraph;

pub(crate) fn append_elements(snapshot: &mut SceneUiSnapshot, scene: &SceneGraph) {
    let room = 128usize.saturating_sub(snapshot.elements.len());
    if room == 0 {
        return;
    }
    let additions: Vec<_> = voxy_gameplay::scrollbar_rects(snapshot, scene)
        .into_iter()
        .take(room)
        .map(|(owner, rect, color)| UiElementSnapshot {
            owner,
            descriptor: UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color,
                layer: i16::MAX,
                enabled: true,
                action: None,
                text: None,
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
            text_align: voxy_gameplay::UiTextAlign::Start,
            text_valign: voxy_gameplay::UiTextVAlign::Top,
            rect,
            clip: Some(rect),
            scroll: [0.0; 2],
            zoom: 1.0,
            scrollable: false,
            enabled: true,
            group_alpha: 1.0,
            interactable: true,
            blocks_raycasts: true,
            selected: None,
        })
        .collect();
    snapshot.elements.extend(additions);
}
