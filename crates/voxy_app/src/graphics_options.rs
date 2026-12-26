//! Validate native graphics selection before creating a window or driver.
use voxy_render::{GraphicsBackend, GraphicsOptions, PresentPreference};

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<GraphicsOptions, String> {
    let mut args = args.into_iter();
    let mut options = GraphicsOptions::default();
    let mut selected = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fallback" => options.force_fallback_adapter = true,
            "--backend" => {
                if selected {
                    return Err("--backend must be specified once".into());
                }
                selected = true;
                options.backend = match args.next().as_deref() {
                    Some("auto") => GraphicsBackend::Auto,
                    Some("metal") => GraphicsBackend::Metal,
                    Some("dx12") => GraphicsBackend::DirectX12,
                    Some("vulkan") => GraphicsBackend::Vulkan,
                    Some("gl") => GraphicsBackend::OpenGl,
                    _ => return Err("--backend expects auto|metal|dx12|vulkan|gl".into()),
                };
            }
            "--present-mode" => {
                options.present = match args.next().as_deref() {
                    Some("auto") => PresentPreference::Default,
                    Some("fifo") => PresentPreference::Fifo,
                    Some("mailbox") => PresentPreference::Mailbox,
                    Some("immediate") => PresentPreference::Immediate,
                    _ => return Err("--present-mode expects auto|fifo|mailbox|immediate".into()),
                };
            }
            _ => {}
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn options(args: &[&str]) -> Result<GraphicsOptions, String> {
        parse(args.iter().map(ToString::to_string))
    }
    #[test]
    fn native_selection_and_other_app_flags() {
        assert_eq!(options(&[]).unwrap().backend, GraphicsBackend::Auto);
        for (name, backend) in [
            ("auto", GraphicsBackend::Auto),
            ("metal", GraphicsBackend::Metal),
            ("dx12", GraphicsBackend::DirectX12),
            ("vulkan", GraphicsBackend::Vulkan),
            ("gl", GraphicsBackend::OpenGl),
        ] {
            let selected = options(&["--gpu-terrain", "--backend", name, "--autopilot"]).unwrap();
            assert_eq!(selected.backend, backend);
            assert!(!selected.force_fallback_adapter);
        }
        assert!(options(&["--fallback"]).unwrap().force_fallback_adapter);
        assert_eq!(
            options(&["--present-mode", "immediate"]).unwrap().present,
            PresentPreference::Immediate
        );
        assert_eq!(options(&[]).unwrap().present, PresentPreference::Default);
        assert!(options(&["--present-mode", "fast"]).is_err());
    }
    #[test]
    fn invalid_or_duplicate_selection_precedes_window_initialization() {
        for args in [
            vec!["--backend"],
            vec!["--backend", "nope"],
            vec!["--backend", "webgpu"],
            vec!["--backend", "metal", "--backend", "vulkan"],
        ] {
            assert!(options(&args).is_err(), "{args:?}");
        }
    }
}

/// Settings file for DLSS / frame generation; `VOXY_GRAPHICS_SETTINGS` overrides
/// the default `graphics.json` in the working directory.
pub fn upscaling_settings_path() -> std::path::PathBuf {
    std::env::var_os("VOXY_GRAPHICS_SETTINGS")
        .map_or_else(|| "graphics.json".into(), std::path::PathBuf::from)
}

/// Load upscaling settings (creating the file with defaults so it can be
/// edited) and resolve them against the active backend's capabilities.
pub fn load_upscaling(
    plugin: &dyn voxy_render::UpscalerPlugin,
) -> Result<voxy_render::ResolvedUpscaling, String> {
    let path = upscaling_settings_path();
    let requested = voxy_render::UpscalingSettings::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !path.exists() {
        // Best effort: a read-only working directory must not block startup.
        let _ = requested.write(&path);
    }
    let resolved = voxy_render::resolve_upscaling(requested, &plugin.capabilities());
    eprintln!(
        "Voxy upscaling backend `{}`: {}",
        plugin.name(),
        resolved.settings.to_json()
    );
    for reason in &resolved.downgrades {
        eprintln!("  upscaling setting downgraded: {reason}");
    }
    Ok(resolved)
}
