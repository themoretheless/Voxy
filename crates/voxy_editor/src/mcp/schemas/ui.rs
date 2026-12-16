//! UI attachments. Keep the authored shape and the same defaults in the
//! inspector, MCP resource, tools and schema completions.
use super::{SchemaEntry, entry};
use voxy_gameplay::{
    UiAccessibility, UiControl, UiDropdown, UiDropdownOption, UiImage, UiInputHints, UiLayoutChild,
    UiLayoutGroup, UiRole, UiScroll, UiTabPage, UiTextAlignment, UiTextInput, UiTextScale,
    UiTooltip,
};

pub(super) fn entries() -> Vec<SchemaEntry> {
    let mut out = vec![
        entry(
            "game.ui-control.v1",
            "ui",
            "Value control attached to game.ui-element.v1. This sample is a checkbox.",
            &UiControl::checkbox(false),
        ),
        entry(
            "game.ui-accessibility.v1",
            "ui",
            "Accessible role, label, description and visibility on an existing UI element.",
            &UiAccessibility {
                role: UiRole::Button,
                label: "Start".into(),
                description: "Start the game".into(),
                hidden: false,
            },
        ),
        entry(
            "game.ui-image.v1",
            "ui",
            "Raster image with UV rectangle, 9-slice borders in logical target pixels, and tint attached to game.ui-element.v1; texture is a logical project asset key or direct path.",
            &UiImage {
                texture: "ui/frame".into(),
                uv_min: [0.0; 2],
                uv_max: [1.0; 2],
                borders: [8.0; 4],
                tint: [1.0; 4],
            },
        ),
        entry(
            "game.ui-text-input.v1",
            "ui",
            "Single-line editable field. Attach to an element with text and a valid font.",
            &UiTextInput {
                text: String::new(),
                max_bytes: 256,
            },
        ),
        entry(
            "game.ui-scroll.v1",
            "ui",
            "Scroll offset and zoom applied to UI descendants.",
            &UiScroll {
                offset: [0.; 2],
                zoom: 1.,
            },
        ),
        entry(
            "game.ui-dropdown.v1",
            "ui",
            "Choices for a dropdown or tab bar. Pair with a matching control and authored options.",
            &UiDropdown {
                options: vec!["First".into(), "Second".into()],
                open: false,
            },
        ),
        entry(
            "game.ui-dropdown-option.v1",
            "ui",
            "Zero-based option on a child of a dropdown or tab bar.",
            &UiDropdownOption { index: 0 },
        ),
        entry(
            "game.ui-tab-page.v1",
            "ui",
            "Content of one zero-based tab in an ancestor tab bar.",
            &UiTabPage { index: 0 },
        ),
        entry(
            "game.ui-tooltip.v1",
            "ui",
            "Delayed hover hint. Set font to a registered font asset ID.",
            &UiTooltip {
                text: "More information".into(),
                font: "interface".into(),
                delay: 0.4,
            },
        ),
    ];
    out.extend(layout_and_text());
    out
}

fn layout_and_text() -> Vec<SchemaEntry> {
    vec![
        entry(
            "game.ui-layout-group.v1",
            "ui",
            "Lay out child elements with spacing, padding, wrapping or a grid.",
            &UiLayoutGroup {
                direction: Default::default(),
                align: Default::default(),
                justify: Default::default(),
                spacing: 4.,
                padding: 4.,
                wrap: false,
                columns: 0,
                auto_size: false,
            },
        ),
        entry(
            "game.ui-layout-child.v1",
            "ui",
            "How a child shares space in a layout group.",
            &UiLayoutChild {
                grow: 1.,
                shrink: 1.,
            },
        ),
        entry(
            "game.ui-text-alignment.v1",
            "ui",
            "Horizontal and vertical text alignment.",
            &UiTextAlignment::default(),
        ),
        entry(
            "game.ui-text-scale.v1",
            "ui",
            "Scale font size relative to a reference viewport.",
            &UiTextScale {
                reference: [960, 540],
            },
        ),
        entry(
            "game.ui-input-hints.v1",
            "ui",
            "Alternative labels for gesture and touch-button navigation.",
            &UiInputHints {
                gestures: "Swipe to move".into(),
                touch_buttons: "Tap to move".into(),
            },
        ),
    ]
}
