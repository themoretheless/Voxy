//! Browser component-registry entries for the scene-UI input runtime codecs.
//!
//! Host-testable so the list cannot silently drift away from the runtime again.

use voxy_scene::{ComponentRegistry, DocumentError};

/// Registers the scene-UI input runtime codecs that
/// `voxy_gameplay::register_scene_presentation` does not cover: controls, text
/// input, scrolling, dropdowns/tab pages, tooltips and layout.
///
/// The browser host builds its component registry explicitly (only codecs with
/// a browser runtime owner). `SceneUiRuntime` already handles all of these, so
/// without their codecs a web scene containing them failed to load with
/// "unknown collection schema" and wheel/drag scrolling or tooltips could
/// never be authored for the browser.
///
/// # Errors
/// Rejects a duplicate schema or type registration.
pub(crate) fn register_input_codecs(registry: &mut ComponentRegistry) -> Result<(), DocumentError> {
    use voxy_gameplay::{
        UiAccessibility, UiControl, UiDropdown, UiDropdownOption, UiLayoutChild, UiLayoutGroup,
        UiScroll, UiTabPage, UiTextInput, UiTooltip,
    };
    registry.register::<UiControl>("game.ui-control.v1")?;
    registry.register::<UiAccessibility>("game.ui-accessibility.v1")?;
    registry.register::<UiTextInput>("game.ui-text-input.v1")?;
    registry.register::<UiScroll>("game.ui-scroll.v1")?;
    registry.register::<UiDropdown>("game.ui-dropdown.v1")?;
    registry.register::<UiDropdownOption>("game.ui-dropdown-option.v1")?;
    registry.register::<UiTabPage>("game.ui-tab-page.v1")?;
    registry.register::<UiTooltip>("game.ui-tooltip.v1")?;
    registry.register::<UiLayoutGroup>("game.ui-layout-group.v1")?;
    registry.register::<UiLayoutChild>("game.ui-layout-child.v1")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_registry_registers_the_scene_ui_input_codecs() {
        let mut registry = ComponentRegistry::default();
        register_input_codecs(&mut registry).unwrap();
        let names: Vec<&str> = registry.schemas().collect();
        for name in [
            "game.ui-control.v1",
            "game.ui-accessibility.v1",
            "game.ui-text-input.v1",
            "game.ui-scroll.v1",
            "game.ui-dropdown.v1",
            "game.ui-dropdown-option.v1",
            "game.ui-tab-page.v1",
            "game.ui-tooltip.v1",
            "game.ui-layout-group.v1",
            "game.ui-layout-child.v1",
        ] {
            assert!(names.contains(&name), "missing {name}: {names:?}");
        }
    }
}
