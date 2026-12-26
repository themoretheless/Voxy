//! Validate native graphics selection before creating a window or driver.
use voxy_render::{GraphicsBackend, GraphicsOptions, PresentPreference};

/// Human-readable requested presentation preference for profile/evidence reports.
#[allow(dead_code)]
#[must_use]
pub const fn present_preference_name(present: PresentPreference) -> &'static str {
    match present {
        PresentPreference::Default => "auto",
        PresentPreference::Fifo => "fifo",
        PresentPreference::Mailbox => "mailbox",
        PresentPreference::Immediate => "immediate",
    }
}

/// Human-readable effective surface present mode after capability fallback.
#[allow(dead_code)]
#[must_use]
pub const fn present_mode_name(mode: wgpu::PresentMode) -> &'static str {
    match mode {
        wgpu::PresentMode::Fifo => "fifo",
        wgpu::PresentMode::Mailbox => "mailbox",
        wgpu::PresentMode::Immediate => "immediate",
        wgpu::PresentMode::AutoVsync => "auto_vsync",
        wgpu::PresentMode::AutoNoVsync => "auto_no_vsync",
        wgpu::PresentMode::FifoRelaxed => "fifo_relaxed",
    }
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<GraphicsOptions, String> {
    let mut args = args.into_iter();
    let mut options = GraphicsOptions::default();
    let mut selected = false;
    let mut present_selected = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" => options.profile_timestamps = true,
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
                if present_selected {
                    return Err("--present-mode must be specified once".into());
                }
                present_selected = true;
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

/// Recommends a default graphics quality tier (`"low"`, `"medium"`, `"high"`, or `"ultra"`)
/// from adapter VRAM capacity in MiB and whether the adapter is a discrete GPU.
#[allow(dead_code)]
pub fn recommend_graphics_tier_for_vram_mb(vram_mb: u64, is_discrete_gpu: bool) -> &'static str {
    let effective_mb = if is_discrete_gpu {
        vram_mb
    } else {
        vram_mb / 2
    };
    if effective_mb >= 10_240 {
        "ultra"
    } else if effective_mb >= 5_120 {
        "high"
    } else if effective_mb >= 2_560 {
        "medium"
    } else {
        "low"
    }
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
            vec!["--present-mode", "fifo", "--present-mode", "mailbox"],
        ] {
            assert!(options(&args).is_err(), "{args:?}");
        }
    }
    #[test]
    fn recommend_graphics_tier_scales_with_vram_and_adapter_class() {
        assert_eq!(recommend_graphics_tier_for_vram_mb(12_288, true), "ultra");
        assert_eq!(recommend_graphics_tier_for_vram_mb(8_192, true), "high");
        assert_eq!(recommend_graphics_tier_for_vram_mb(8_192, false), "medium");
        assert_eq!(recommend_graphics_tier_for_vram_mb(2_048, false), "low");
    }
    #[test]
    fn present_names_cover_requested_and_effective_modes() {
        assert_eq!(present_preference_name(PresentPreference::Default), "auto");
        assert_eq!(present_preference_name(PresentPreference::Fifo), "fifo");
        assert_eq!(
            present_preference_name(PresentPreference::Mailbox),
            "mailbox"
        );
        assert_eq!(
            present_preference_name(PresentPreference::Immediate),
            "immediate"
        );
        assert_eq!(present_mode_name(wgpu::PresentMode::Fifo), "fifo");
        assert_eq!(present_mode_name(wgpu::PresentMode::Mailbox), "mailbox");
        assert_eq!(present_mode_name(wgpu::PresentMode::Immediate), "immediate");
        assert_eq!(
            present_mode_name(wgpu::PresentMode::AutoVsync),
            "auto_vsync"
        );
        assert_eq!(
            present_mode_name(wgpu::PresentMode::AutoNoVsync),
            "auto_no_vsync"
        );
    }
}

/// Settings file for DLSS / frame generation; `VOXY_GRAPHICS_SETTINGS` overrides
/// the default `graphics.json` in the working directory.
#[allow(dead_code)] // Also compiled into examples that do not load these settings.
pub fn upscaling_settings_path() -> std::path::PathBuf {
    std::env::var_os("VOXY_GRAPHICS_SETTINGS")
        .map_or_else(|| "graphics.json".into(), std::path::PathBuf::from)
}

/// Load upscaling settings (creating the file with defaults so it can be
/// edited) and resolve them against the active backend's capabilities.
#[allow(dead_code)] // Also compiled into examples that do not load these settings.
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
