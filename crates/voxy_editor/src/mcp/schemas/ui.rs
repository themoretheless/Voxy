//! UI attachments. Keep the authored shape and the same defaults in the
//! inspector, MCP resource, tools and schema completions.
use super::{SchemaEntry, entry};
use std::collections::BTreeMap;
use voxy_gameplay::{
    LocalizationAssetEntry, LocalizationAssetTable, LocalizationEntry, LocalizationLocale,
    LocalizationTable, UiAccessibility, UiAspectMode, UiAspectRatioFitter, UiButtonTransition,
    UiCanvasGroup, UiControl, UiControlDirection, UiDropdown, UiDropdownOption, UiImage,
    UiImageAspectFit, UiImageFillMethod, UiImageMode, UiInputHints, UiLayoutChild, UiLayoutGroup,
    UiLocalizedDropdownOptions, UiLocalizedFont, UiLocalizedImage, UiLocalizedInputHints,
    UiLocalizedText, UiLocalizedTooltip, UiRichText, UiRole, UiScroll, UiSpriteElement,
    UiSpriteImage, UiSpriteTransition, UiTabPage, UiTextAlignment, UiTextBestFit, UiTextInput,
    UiTextInputContentType, UiTextInputLineType, UiTextOutline, UiTextOverflow, UiTextScale,
    UiTextShadow, UiTextSpacing, UiTooltip, VideoAspectRatio, VideoPlayerElement,
};

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists UI, localization and video schemas"
)]
pub(super) fn entries() -> Vec<SchemaEntry> {
    let mut out = vec![
        entry(
            "game.ui-sprite.v1",
            "ui",
            "Named UI sprite asset: texture atlas key, normalized UV rectangle, optional 9-slice borders in logical pixels, optional source pixel size and pixels-per-unit scale shared by UiSpriteImage references.",
            &UiSpriteElement {
                name: "button".into(),
                texture: "ui/atlas".into(),
                uv_min: [0.0, 0.0],
                uv_max: [0.5, 0.5],
                borders: [8.0; 4],
                source_size: Some([64.0, 64.0]),
                pixels_per_unit: Some(1.0),
            },
        ),
        entry(
            "game.ui-sprite-image.v1",
            "ui",
            "Named sprite reference on game.ui-element.v1: resolves the active UiSpriteElement's texture/UV/borders/source size/pixels-per-unit into the snapshot image, preserving same-owner UiImage tint and other fields; an unknown or inactive sprite rejects extraction.",
            &UiSpriteImage {
                sprite: "button".into(),
            },
        ),
        entry(
            "game.ui-canvas-group.v1",
            "ui",
            "Unity CanvasGroup-like modifier on a node: alpha 0..=1 multiplies snapshot color/text/image alpha for the node and UI descendants; interactable=false gates UI input; blocks_raycasts=false makes the subtree transparent to pointer raycasts; ignore_parent_groups resets inheritance.",
            &UiCanvasGroup {
                alpha: 0.5,
                interactable: false,
                blocks_raycasts: false,
                ignore_parent_groups: false,
            },
        ),
        entry(
            "game.ui-control.v1",
            "ui",
            "Value control attached to game.ui-element.v1: checkbox/radio (checked), slider (value in min..max with optional step), read-only progress indicator, dropdown or tab bar. direction selects the value axis for slider fill/knob and progress indicator geometry: left_to_right (legacy default, omitted), right_to_left, bottom_to_top or top_to_bottom. Horizontal directions keep the legacy track; vertical directions centre a 20%-wide slider track (25% progress track) and fill from the bottom or top. Pointer click/drag mapping and slider arrow keys follow the same axis and sign (RTL: Left increments, TTB: Down increments; cross-axis arrows keep moving focus). Other control kinds ignore direction. This sample is a bottom_to_top slider.",
            &UiControl::slider(0.5, 0.0, 1.0, 0.0)
                .unwrap()
                .with_direction(UiControlDirection::BottomToTop),
        ),
        entry(
            "game.localization-table.v1",
            "ui",
            "Scene-wide text localization table: optional unique `name` (omitted = legacy unnamed table), declared locales, default/fallback locale and keyed translations. A lone active table is selected by default; multiple active text tables require unique names and a `game.localization-locale.v1` `table` selection.",
            &LocalizationTable {
                name: Some("hud".into()),
                default_locale: "en-US".into(),
                fallback_locale: Some("fr-FR".into()),
                locales: vec!["en-US".into(), "fr-FR".into(), "de-DE".into()],
                entries: vec![LocalizationEntry {
                    key: "menu.start".into(),
                    translations: BTreeMap::from([
                        ("en-US".into(), "Start {name}".into()),
                        ("fr-FR".into(), "Commencer {name}".into()),
                        ("de-DE".into(), "Starten {name}".into()),
                    ]),
                }],
            },
        ),
        entry(
            "game.localization-asset-table.v1",
            "ui",
            "Scene-wide localization table mapping keys to UI image texture keys; declared locales, default/fallback locale, one active table allowed. Always single and scene-wide: the locale selector's `table` selects only text tables and `pseudo` never rewrites asset keys. Asset keys are nonempty <=1024 bytes without control characters; same bounds as the text table.",
            &LocalizationAssetTable {
                default_locale: "en-US".into(),
                fallback_locale: Some("fr-FR".into()),
                locales: vec!["en-US".into(), "fr-FR".into(), "de-DE".into()],
                entries: vec![LocalizationAssetEntry {
                    key: "ui.hero".into(),
                    translations: BTreeMap::from([
                        ("en-US".into(), "ui/hero_en".into()),
                        ("fr-FR".into(), "ui/hero_fr".into()),
                        ("de-DE".into(), "ui/hero_de".into()),
                    ]),
                }],
            },
        ),
        entry(
            "game.localization-locale.v1",
            "ui",
            "Active text-table selector and locale: selected locale, ordered fallback_locales, then legacy fallback_locale and default_locale. Optional `table` names the active `game.localization-table.v1` when several are active (omitted selects a lone table); `pseudo: true` pseudo-localizes display text, tooltip/dropdown/input-hint extras and accessibility copies for QA without changing placeholders, numbers or asset keys. Match host tags case-insensitively from exact to shorter BCP 47 prefixes via match_scene_locale / switch_scene_locale_for_tag.",
            &LocalizationLocale {
                locale: "fr-FR".into(),
                fallback_locales: vec!["en-US".into()],
                pseudo: true,
                table: Some("hud".into()),
            },
        ),
        entry(
            "game.ui-localized-text.v1",
            "ui",
            "Localization key and bounded arguments attached to game.ui-element.v1; resolves into the element's UiText content without mutating the scene.",
            &UiLocalizedText {
                key: "menu.start".into(),
                arguments: BTreeMap::from([("name".into(), "Ada".into())]),
            },
        ),
        entry(
            "game.ui-localized-image.v1",
            "ui",
            "Localization key on a same-owner game.ui-element.v1 plus game.ui-image.v1 or game.ui-sprite-image.v1; resolves the active asset table's texture key into the snapshot after sprite resolution (texture only) without mutating the scene. A missing key or translation keeps the authored/sprite texture.",
            &UiLocalizedImage {
                key: "ui.hero".into(),
            },
        ),
        entry(
            "game.ui-localized-font.v1",
            "ui",
            "Localizes snapshot UiText.font on a same-owner game.ui-element.v1 using the active asset table (selected locale -> fallback -> default); font only, missing keeps authored font, textless element is a validated no-op, authored scene untouched.",
            &UiLocalizedFont {
                key: "ui.font.body".into(),
            },
        ),
        entry(
            "game.ui-localized-tooltip.v1",
            "ui",
            "Localized UiTooltip text for the same-owner game.ui-element.v1 + game.ui-tooltip.v1; a missing key keeps the authored tooltip.",
            &UiLocalizedTooltip {
                key: "tooltip.play".into(),
                arguments: BTreeMap::from([("name".into(), "Ada".into())]),
            },
        ),
        entry(
            "game.ui-localized-dropdown-options.v1",
            "ui",
            "Localized labels for a same-owner game.ui-dropdown.v1, one per authored option (length must match); missing keys keep authored labels.",
            &UiLocalizedDropdownOptions {
                options: vec![
                    UiLocalizedText {
                        key: "option.graphics".into(),
                        arguments: BTreeMap::new(),
                    },
                    UiLocalizedText {
                        key: "option.audio".into(),
                        arguments: BTreeMap::from([("count".into(), "2".into())]),
                    },
                ],
            },
        ),
        entry(
            "game.ui-localized-input-hints.v1",
            "ui",
            "Localized replacements for both same-owner game.ui-input-hints.v1 variants; missing keys keep authored hints.",
            &UiLocalizedInputHints {
                gestures: UiLocalizedText {
                    key: "hints.gestures".into(),
                    arguments: BTreeMap::new(),
                },
                touch_buttons: UiLocalizedText {
                    key: "hints.buttons".into(),
                    arguments: BTreeMap::from([("action".into(), "jump".into())]),
                },
            },
        ),
        entry(
            "game.video-player.v1",
            "ui",
            "Image-sequence video player on a game.ui-element.v1 + game.ui-image.v1 owner: ordered frame texture keys, fps 0.1..120, loop/autoplay/start_frame, optional aspect_ratio fit modes (no_scaling default) and source_size. Optional sheet (texture, columns/rows 1..16, frame_count 1..240 <= columns*rows) takes precedence over frames (which may be omitted): the runtime writes sheet.texture and the row-major cell uv_min/uv_max into UiImage, so legacy frame-list players leave UVs untouched. Non-no_scaling modes write the matching UiImage.aspect_fit and source_size on runtime sync; no_scaling leaves authored image aspects untouched. time_update_mode game_time (default) or unscaled_game_time is authored metadata only (fixed-step runtime has no timescale; both advance identically). render_mode api_only (default), render_texture, material_override, camera_far_plane or camera_near_plane; time_reference freerun (default), internal_time or external_time; wait_for_first_frame (default false); and skip_on_drop (default true) are descriptor-derived metadata only and never checkpointed: frames always go to the same-owner UiImage (no host render target/camera plane), the fixed-step clock is the only time source (no external clock fed), frames are immediately ready (no first-frame wait), and multi-frame steps always jump to the target frame (skip_on_drop=false is accepted but not honoured). Audio is metadata only too and never checkpointed: audio_output_mode none (default), audio_source or direct; audio_track_count 0..64 (default 0, so there are no audio tracks unless metadata declares them); controlled_audio_track_count (default 0, <= audio_track_count); controlled_audio_tracks (per-slot track indices < audio_track_count, at most controlled_audio_track_count entries, unlisted slots map to themselves); mute (default false); volume 0..=1 (default 1.0). Voxy decodes no audio and has no audio output path. runtime adds manual step_frames(owner, frames), seek_relative(owner, seconds), and clock_time/is_looping/time_update_mode/render_mode/time_reference/wait_for_first_frame/skip_on_drop/audio_output_mode/audio_track_count/controlled_audio_track_count/controlled_audio_tracks/controlled_audio_track/mute/volume getters. Animated GIF atlas workflow: a texture key may resolve to GIF bytes, which voxy_render::ImageAsset::decode (and decode_gif_atlas) decode into one RGBA8 atlas with every frame composited (disposal/transparency) row-major over the deterministic auto grid columns=ceil(sqrt(frame_count)), rows=ceil(frame_count/columns) (1 -> 1x1, 5 -> 3x2, 7 -> 3x3; at most 240 frames; unused trailing cells transparent); the grid, cell size and per-frame GIF delays in centiseconds are exposed as ImageAsset::gif() metadata. Author sheet {texture:\"ui/clip.gif\", columns, rows, frame_count} with those grid values, frames_per_second at the clip's average rate (per-frame delays are metadata only; player timing is constant fps) and source_size=[frame_width, frame_height] (on UiImage, or on the player with a non-no_scaling aspect_ratio). The existing sheet path writes texture and row-major cell UVs unchanged; loop/autoplay/start_frame/seeking/checkpoint work as for any sheet. No video container codec or audio decoding.",
            &VideoPlayerElement {
                frames: vec!["ui/frame0".into(), "ui/frame1".into(), "ui/frame2".into()],
                frames_per_second: 12.0,
                looping: true,
                autoplay: false,
                start_frame: 0,
                playback_speed: 1.0,
                time_update_mode: voxy_gameplay::VideoTimeUpdateMode::GameTime,
                render_mode: voxy_gameplay::VideoRenderMode::ApiOnly,
                time_reference: voxy_gameplay::VideoTimeReference::Freerun,
                wait_for_first_frame: false,
                skip_on_drop: true,
                audio_output_mode: voxy_gameplay::VideoAudioOutputMode::None,
                audio_track_count: 0,
                controlled_audio_track_count: 0,
                controlled_audio_tracks: Vec::new(),
                mute: false,
                volume: 1.0,
                aspect_ratio: VideoAspectRatio::FitInside,
                source_size: Some([1280.0, 720.0]),
                name: Some("Intro".into()),
                sheet: None,
            },
        ),
    ];
    out.extend(widget_entries());
    out.extend(layout_and_text());
    out
}

#[expect(
    clippy::too_many_lines,
    reason = "one widget catalog function lists button, transition, accessibility and image entries"
)]
fn widget_entries() -> Vec<SchemaEntry> {
    vec![
        entry(
            "game.ui-button-transition.v1",
            "ui",
            "Unity Selectable ColorTint-like button state colours on a same-owner game.ui-element.v1: replaces the snapshot fill colour for normal/hover/pressed/disabled and linearly fades over fade_duration seconds; CanvasGroup alpha still multiplies alpha.",
            &UiButtonTransition::default(),
        ),
        entry(
            "game.ui-sprite-transition.v1",
            "ui",
            "Unity Selectable SpriteSwap-like sprite states on a same-owner game.ui-element.v1 with a game.ui-image.v1 or game.ui-sprite-image.v1: normal/hover/pressed/disabled name active game.ui-sprite.v1 definitions (optional states fall back to normal). Runtime swaps the snapshot image's texture/UV/borders/source size/pixels-per-unit instantly for pointer, keyboard and CanvasGroup state, keeping authored UiImage tint/mode/fill and multiplying CanvasGroup alpha; localized image textures still win for texture. No fade.",
            &UiSpriteTransition {
                normal: "button".into(),
                hover: Some("button_hover".into()),
                pressed: Some("button_pressed".into()),
                disabled: Some("button_disabled".into()),
            },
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
            "Raster image with UV rectangle, tint and Simple/Sliced/Tiled/Filled geometry attached to game.ui-element.v1; borders are logical target pixels, fill/tile options and optional source_size/aspect_ratio control aspect, tiling and 9-slice scale. aspect_fit selects Unity AspectRatioFitter-like fit_inside (legacy preserve_aspect), fit_outside, fit_horizontally, fit_vertically or stretch before mode geometry; explicit aspect_fit overrides preserve_aspect.",
            &UiImage {
                texture: "ui/frame".into(),
                uv_min: [0.0; 2],
                uv_max: [1.0; 2],
                borders: [8.0; 4],
                tint: [1.0; 4],
                mode: UiImageMode::Filled,
                preserve_aspect: true,
                aspect_fit: Some(UiImageAspectFit::FitInside),
                aspect_ratio: Some(1.777_777_8),
                pixels_per_unit_multiplier: 2.0,
                fill_center: false,
                fill_method: UiImageFillMethod::Radial360,
                fill_origin: 2,
                fill_amount: 0.75,
                fill_clockwise: false,
                tile_size: Some([32.0, 32.0]),
                source_size: Some([1280.0, 720.0]),
            },
        ),
        entry(
            "game.ui-text-input.v1",
            "ui",
            "Editable field (single-line by default). Attach to an element with text and a valid font. Optional placeholder (<= max_bytes, control-free except multiline \\n, not localized) is painted in placeholder_color (default [0.6, 0.6, 0.6, 0.8]) while the runtime value is empty and the field is unfocused; read_only (default false) blocks inserts, deletes, paste, cut, undo/redo and accessibility value replacement while keeping focus, caret movement, selection and copy. content_type (default standard) selects Unity InputField content/character-validation parity: standard, password (display and accessibility mask each raw scalar as *, raw value preserved), integer_number (ASCII digits and optional single leading -), decimal_number (one . or , normalized to ., optional leading -), alphanumeric (Unicode letters/digits), name (letters/digits, space, - _ . '), email_address (ASCII local/domain characters with at most one @). Typing, IME, paste and value replacement accept the filtered subset; rejected-only edits are silent no-ops while deletion, undo and redo are unchanged. Optional character_limit (1..=4096 Unicode scalars; omitted means unlimited and 0 is rejected) caps the raw runtime value like Unity InputField.characterLimit: content-type filtering runs first, then accepted inserted text is truncated so the resulting value holds at most character_limit scalars (the placeholder is not counted); max_bytes remains a separate UTF-8 byte budget, both limits apply, and undo/redo snapshots over a tightened limit are dropped. line_type (default single_line; skipped in JSON) selects Unity InputField.lineType parity: single_line is the legacy field; multi_line_submit and multi_line_newline lay the field out as multiline with hard \\n rows and clip-width wrapping instead of a single-line scrolling window, allow \\n in authored text/placeholder/paste/accessibility replacement and count it as one scalar (only content_type standard accepts newline input; password and the filtered types reject it, and other control characters stay invalid). multi_line_submit keeps the legacy Enter submit/blur path (text focus is cleared), while multi_line_newline routes Enter through the text-insert path so content filtering, character_limit and max_bytes apply to the inserted newline. Multiline fields support per-line caret/click/selection layout and per-hard-line Home/End; they ignore UiTextOverflow like other editable fields.",
            &UiTextInput {
                text: String::new(),
                max_bytes: 256,
                placeholder: Some("Enter amount".into()),
                read_only: false,
                placeholder_color: [0.72, 0.76, 0.82, 0.65],
                content_type: UiTextInputContentType::IntegerNumber,
                character_limit: Some(8),
                line_type: UiTextInputLineType::MultiLineNewline,
            },
        ),
        entry(
            "game.ui-scroll.v1",
            "ui",
            "Scroll offset and zoom applied to UI descendants. Optional opt-in drag inertia (inertia, default false) keeps coasting after a pointer drag release; deceleration_rate (0..=1, default 0.135) is the Unity ScrollRect per-second velocity multiplier. elasticity (0..=1, default 0) opts into Unity ScrollRect elastic overscroll: drag/wheel excess beyond content bounds maps to boundary + excess * elasticity (capped at 100 logical px) and springs back to the exact bound; 0 keeps legacy clamping.",
            &UiScroll {
                offset: [0.; 2],
                zoom: 1.,
                inertia: true,
                deceleration_rate: 0.5,
                elasticity: 0.5,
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
    ]
}

fn aspect_ratio_fitter_entry() -> SchemaEntry {
    entry(
        "game.ui-aspect-ratio-fitter.v1",
        "ui",
        "Unity AspectRatioFitter-style rect policy on a same-owner game.ui-element.v1 (presence enables; unknown fields reject; no UiImage or text is required; inactive owners validate; absent keeps the legacy layout bit-identical). aspect_ratio is width / height in 0.01..=10000 (default 1.0) and mode is snake_case: width_controls_height (default; keeps the top-left corner, height = width / aspect_ratio), height_controls_width (keeps the top-left corner, width = height * aspect_ratio), fit_in_parent (largest aspect-correct rect inside the containing UiElement rect, or the viewport for a root, centred) or envelope_parent (smallest aspect-correct rect covering it, centred). Fitting is applied after layout groups during snapshot extraction: the fitted rect drives the element's image, text, clip and pointer region, and UI children resolve relative to the fitted parent rect (layout-group siblings are not re-flowed). Derived extents are capped at 1,000,000 logical pixels by uniform scaling; invalid or zero-sized parents and non-finite results are a no-op. The resolved rect is derived at extraction and never mutates authored UiElement origin/size; checkpoints store only the optional aspect_ratio_fitter descriptor. This sample is a 16:9 (1.777:1) fit_in_parent element.",
        &UiAspectRatioFitter {
            aspect_ratio: 1.777_777_8,
            mode: UiAspectMode::FitInParent,
        },
    )
}

fn layout_and_text() -> Vec<SchemaEntry> {
    let mut out = vec![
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
            "game.ui-text-spacing.v1",
            "ui",
            "Unity-style spacing for a same-owner game.ui-element.v1 label: line_spacing 0.5..=3.0 multiplies the paragraph line height (default 1.0); character_spacing -10..=50 adds that many logical pixels after every shaped glyph advance (default 0.0); word_spacing -10..=50 adds that many logical pixels once after each inter-word Unicode whitespace cluster, so leading/trailing whitespace and a trailing space get no extra gap (default 0.0, omitted on the wire when zero so legacy JSON stays byte-identical). All three compose and are used for wrapping, alignment and caret/click metrics; negative values tighten and effective glyph advances clamp at zero. Textless elements are no-ops; rich-text tags and text effects use the same effective spacing.",
            &UiTextSpacing {
                line_spacing: 1.25,
                character_spacing: 2.0,
                word_spacing: 1.0,
            },
        ),
        entry(
            "game.ui-text-best-fit.v1",
            "ui",
            "Unity Text resizeTextForBestFit-style auto-sizing for a same-owner game.ui-element.v1 label: min_size 1..=128 (default 8.0), max_size 1..=128 (default 32.0), min_size <= max_size, no enabled flag (presence enables, unknown fields reject; textless elements are validated no-ops). Candidates are max_size, then descending integer sizes strictly between the bounds, then min_size; the largest candidate whose prepared shaped run has advance width <= element rect width and rendered block height (line count * effective paragraph line height, including UiTextSpacing line_spacing) <= rect height wins, and if none fits the run is still prepared at min_size (may overflow). Uses the same spacing/rich-text/fallback shaping; the chosen size is exposed on PreparedUiText.font_size and drives glyphs, caret/click metrics and rich-text decoration baselines/line heights; absent component keeps authored UiText.size exactly.",
            &UiTextBestFit {
                min_size: 8.0,
                max_size: 32.0,
            },
        ),
        entry(
            "game.ui-text-overflow.v1",
            "ui",
            "Unity-style max-line clipping and ellipsis for a same-owner game.ui-element.v1 label (presence enables; no enabled flag, unknown fields reject; textless elements are validated no-ops). max_lines is 1..=16 (default 1) and ellipsis defaults to true. prepare_ui_text* wraps at the element clip width: when the text needs more rows than max_lines the visible layout is clipped to max_lines (glyphs after the last visible line omitted, caret/click/selection metrics built from the visible text only) and with ellipsis=true the last visible row is shortened to the longest UTF-8 prefix whose shape with an appended U+2026 ellipsis fits the clip width (binary search; trailing whitespace is trimmed before the ellipsis; a single unbreakable word wider than the clip is ellipsized too). Rich-text markup is parsed before clipping so the stripped plain text is truncated while decorations follow the visible glyphs. Best-fit measures the capped line count (min(rendered, max_lines) * line_height). PreparedUiText exposes line_count, truncated and visible_text; source keeps the authored text. Resolved truncation is derived at prepare time and never checkpointed; only the descriptor is stored in snapshot/layout checkpoints. Absent component keeps the legacy layout bit-identical; editable single-line scrolling fields ignore the policy.",
            &UiTextOverflow {
                max_lines: 2,
                ellipsis: true,
            },
        ),
        entry(
            "game.ui-text-shadow.v1",
            "ui",
            "Unity Shadow-style single offset copy of a same-owner game.ui-element.v1 label: offset in logical pixels (-1024..=1024, default [1,1]) and own RGBA colour (0..=1, default 50% black) painted behind the outline and main text; CanvasGroup alpha multiplies, textless elements are no-ops.",
            &UiTextShadow::default(),
        ),
        entry(
            "game.ui-text-outline.v1",
            "ui",
            "Unity Outline-style four-neighbour ring (left, right, up, down copies at ±distance logical pixels) behind a same-owner game.ui-element.v1 label, above the shadow and below the main text: own RGBA colour (0..=1, default opaque black) and distance 0.5..=16 (default 1.0); CanvasGroup alpha multiplies, textless elements are no-ops.",
            &UiTextOutline::default(),
        ),
        entry(
            "game.ui-rich-text.v1",
            "ui",
            "Marker on a same-owner game.ui-element.v1 label enabling inline rich-text markup: <color=#RGB|#RRGGBB|#RRGGBBAA>...</color> (basic named colours), <u>...</u> underline, <s>...</s> strikethrough, <b>...</b> faux bold (a second main-pass glyph copy at +0.5 logical px, not a font weight) and <i>...</i> faux italic (synthetic oblique shear: each main-pass glyph quad's top edge shifts right by 0.2 * glyph height around its bottom edge; shadow/outline passes stay un-sheared, bold copies are sheared too, underline/strikethrough quads stay horizontal) and <size=1..128>...</size> absolute logical-pixel font sizes (plain unsigned decimal, optional fraction; no sign, exponent, unit or percent; 0/129/NaN/etc stay literal). Tag names/hex are ASCII case-insensitive, whitespace before '>' is accepted, tags nest with colours (inner flags inherit and add; an inner size wins for its bytes and the outer size resumes after </size>), unclosed tags extend to the end, << escapes '<', malformed or unmatched tags stay literal. Parsed after localization/pseudo/format; snapshot UiText.content is stripped plain text and carries sorted non-overlapping byte-range spans with an optional colour override, underline/strikethrough/bold/italic flags and an optional absolute font_size (a size-only span is valid and serializes without other fields; None omits the key). Span RGB replaces the main glyph colour and span alpha multiplies UiText.color alpha (CanvasGroup alpha included); style-only spans keep the base colour. Mixed-size labels shape one run with per-glyph sizes and a shared per-line baseline (line height = max(1, max size on line * 1.2) * line_spacing; block top = label top; underline offset/thickness follow each glyph size, strikethrough stays on the line ink band); best-fit scales only the base UiText.size, <size> stays absolute, and its block height sums the per-line heights; overflow/ellipsis clip the visible sized rows and append a base-size ellipsis; all-equal sizes keep the legacy uniform path bit-for-bit. Underline/strikethrough quads use the glyph main colour and paint after the main glyphs clipped to the text clip; shadow/outline passes keep their own uniform colour and never carry styles; textless elements are no-ops; editable game.ui-text-input.v1 owners are rejected.",
            &UiRichText::default(),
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
    ];
    out.push(aspect_ratio_fitter_entry());
    out
}
