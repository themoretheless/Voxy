//! CPU-only block-level font fallback check.
use voxy_gameplay::{
    UiElement, UiText, extract_scene_ui, prepare_ui_text, prepare_ui_text_with_fallbacks,
};
use voxy_scene::{SceneGraph, Transform};
use voxy_text::{FontLimits, TextFont};

fn main() {
    let primary_bytes = std::fs::read("/System/Library/Fonts/Supplemental/Arial.ttf")
        .or_else(|_| std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"))
        .expect("primary font");
    let fallback_bytes = std::fs::read("/System/Library/Fonts/Hiragino Sans GB.ttc")
        .or_else(|_| std::fs::read("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"))
        .expect("CJK fallback font");
    let limits = FontLimits {
        max_font_bytes: 32 * 1024 * 1024,
        max_glyph_pixels: 16384,
        max_size: 128.0,
    };
    let primary = TextFont::parse(&primary_bytes, limits).expect("primary");
    let fallback = TextFont::parse(&fallback_bytes, limits).expect("fallback");
    assert!(!primary.supports_text("Hello 世界"));
    assert!(fallback.supports_text("世界"));

    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).expect("node");
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.2, 0.3, 0.4, 1.0],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(UiText {
                    font: "interface".into(),
                    content: "Hello 世界".into(),
                    size: 24.0,
                    color: [1.0; 4],
                }),
            },
        )
        .expect("element");
    let snapshot = extract_scene_ui(&scene, [200.0, 80.0], 1).expect("snapshot");
    assert!(prepare_ui_text(&snapshot, |_| Some(&primary)).is_err());
    let prepared =
        prepare_ui_text_with_fallbacks(&snapshot, |_| Some(&primary), &[&fallback]).expect("text");
    println!(
        "fallback: primary_coverage={} fallback_coverage={} glyphs={}",
        primary.supports_text("Hello 世界"),
        fallback.supports_text("Hello 世界"),
        prepared[0].run.glyphs().len()
    );
}
