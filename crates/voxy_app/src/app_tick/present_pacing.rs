//! Window redraw pacing for the profile stress paths.
//!
//! Explicit non-vsync presentation (`--present-mode immediate`, or `mailbox` where the
//! driver offers it) only removes the swapchain display-sync block; the winit run loop
//! must also be driven with `Poll` so redraws do not wait for the next display refresh or
//! compositor wakeup. The default/FIFO path keeps `Wait`.

use super::*;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ControlFlow;
use winit::window::{Window, WindowAttributes};

/// `--window-monitor <name|refresh:MHZ|size:WxH>`: place the stress window on a secondary
/// monitor (matched against the monitor name, or by refresh/size when winit reports a
/// generic name) instead of the main display. None when absent (default unchanged).
pub(crate) fn window_monitor_from_args() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--window-monitor" {
            return args.next().filter(|name| !name.is_empty());
        }
    }
    None
}

/// Window/graphics mode flags parsed from the command line and environment.
pub(crate) struct WindowModes {
    pub bodycam: bool,
    pub clean_cam: bool,
    pub camcorder: bool,
    pub far_photoreal_fast: bool,
    pub near_photoreal_fast: bool,
    pub vegetation_reduced: bool,
    pub photoreal_scale: f32,
    pub bodycam_quality: &'static str,
}

/// Resolves `--bodycam-quality` presets and `--photoreal-scale` overrides.
///
/// Presets (beyond render scale, each tier adds shader/vegetation cuts):
/// `full` = 1.0 + full near/far/vegetation (default), `high` = 0.85 + full near/far/veg,
/// `balanced` = 0.75 + near-PBR LOD + far-detail LOD + full vegetation,
/// `performance` = 0.5 + near-PBR LOD + far-detail LOD + reduced vegetation (every other
/// active plant instance dropped deterministically). An explicit `--photoreal-scale`
/// overrides the preset scale; `--far-photoreal-fast`, `--near-photoreal-fast` and
/// `--vegetation-reduced` force the respective toggles.
/// Returns (scale, label, far_fast, near_fast, vegetation_reduced).
pub(crate) fn resolve_photoreal(
    quality: Option<&str>,
    scale_override: Option<f32>,
    explicit_far_fast: bool,
    explicit_near_fast: bool,
    explicit_vegetation_reduced: bool,
) -> Result<(f32, &'static str, bool, bool, bool), String> {
    let (preset_scale, preset_far, preset_near, preset_veg, preset_label) = match quality {
        None | Some("full") => (1.0, false, false, false, "full"),
        Some("high") => (0.85, false, false, false, "high"),
        Some("balanced") => (0.75, true, true, false, "balanced"),
        Some("performance") => (0.5, true, true, true, "performance"),
        Some(other) => {
            return Err(format!(
                "--bodycam-quality expects full|high|balanced|performance, got {other:?}"
            ));
        }
    };
    let scale = scale_override.unwrap_or(preset_scale);
    if !scale.is_finite() || !(0.25..=1.0).contains(&scale) {
        return Err("--photoreal-scale must be finite and within 0.25..=1.0".into());
    }
    let label = if quality.is_some() {
        preset_label
    } else if scale_override.is_some() && (scale - 1.0).abs() > 1e-6 {
        "custom"
    } else {
        "full"
    };
    Ok((
        scale,
        label,
        explicit_far_fast || preset_far,
        explicit_near_fast || preset_near,
        explicit_vegetation_reduced || preset_veg,
    ))
}

/// Parses the presentation-mode flags before the window is created.
pub(crate) fn parse_window_modes() -> Result<WindowModes, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |names: &[&str]| args.iter().any(|arg| names.contains(&arg.as_str()));
    let value = |flag: &str| -> Result<Option<String>, String> {
        let mut matches = args
            .iter()
            .enumerate()
            .filter(|(_, arg)| arg.as_str() == flag);
        let Some((index, _)) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err(format!("{flag} must be specified once"));
        }
        let Some(text) = args.get(index + 1) else {
            return Err(format!("{flag} expects a value"));
        };
        Ok(Some(text.clone()))
    };
    let camcorder = has(&["--camcorder", "--videocam", "--video"])
        || std::env::var("VOXY_CAMCORDER").is_ok_and(|value| value == "1");
    let clean_cam = !camcorder
        && (crate::animals::check_requested()
            || has(&["--cam", "--clean-cam"])
            || std::env::var("VOXY_CAM").is_ok_and(|value| value == "1"));
    let bodycam = camcorder
        || clean_cam
        || has(&["--bodycam", "--photoreal"])
        || std::env::var("VOXY_BODYCAM").is_ok_and(|value| value == "1");
    let quality_arg = value("--bodycam-quality")?;
    let scale_arg = match value("--photoreal-scale")? {
        Some(text) => Some(
            text.parse::<f32>()
                .map_err(|_| format!("--photoreal-scale expects a number, got {text:?}"))?,
        ),
        None => None,
    };
    let explicit_far_fast = has(&["--far-photoreal-fast"]);
    let explicit_near_fast = has(&["--near-photoreal-fast"]);
    let explicit_vegetation_reduced = has(&["--vegetation-reduced"]);
    let (
        photoreal_scale,
        bodycam_quality,
        far_photoreal_fast,
        near_photoreal_fast,
        vegetation_reduced,
    ) = resolve_photoreal(
        quality_arg.as_deref(),
        scale_arg,
        explicit_far_fast,
        explicit_near_fast,
        explicit_vegetation_reduced,
    )?;
    Ok(WindowModes {
        bodycam,
        clean_cam,
        camcorder,
        far_photoreal_fast,
        near_photoreal_fast,
        vegetation_reduced,
        photoreal_scale,
        bodycam_quality,
    })
}

/// Default window attributes for the stress/profile window (hidden until the scene is
/// ready; 1920x1080 non-resizable in profile mode).
pub(crate) fn window_attributes(profile: bool, title: String) -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(title)
        .with_visible(false)
        .with_inner_size(winit::dpi::LogicalSize::new(1280, 720));
    if profile {
        attributes
            .with_inner_size(PhysicalSize::new(1920, 1080))
            .with_resizable(false)
    } else {
        attributes
    }
}

/// Moves the still-hidden window onto the requested secondary monitor by probing winit
/// screen positions until `current_monitor()` reports the target refresh/size/name. winit's
/// window position coordinate space relative to multiple/mixed-scale displays is not
/// directly exposed, so this avoids guessing the conversion and never shows the window on
/// the main display before the move succeeds.
pub(crate) fn place_window_on_monitor(
    window: &Window,
    event_loop: &ActiveEventLoop,
    wanted: &str,
    target_size: PhysicalSize<u32>,
) -> Option<String> {
    let target = event_loop.available_monitors().find(|monitor| {
        if let Some(rest) = wanted.strip_prefix("refresh:") {
            return rest
                .parse::<u32>()
                .ok()
                .is_some_and(|hz| monitor.refresh_rate_millihertz() == Some(hz * 1000));
        }
        if let Some(rest) = wanted.strip_prefix("size:") {
            return rest
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
                .is_some_and(|(w, h)| monitor.size().width == w && monitor.size().height == h);
        }
        monitor.name().is_some_and(|name| name.contains(wanted))
    })?;
    let wanted_name = target.name();
    let wanted_refresh = target.refresh_rate_millihertz();
    let wanted_size = target.size();
    let monitor_pos = target.position();
    let mut xs = vec![
        monitor_pos.x,
        monitor_pos.x - 3200,
        monitor_pos.x - 1600,
        -3200,
        -1600,
        0,
        480,
        960,
        1440,
        1920,
        2400,
        3200,
        3840,
    ];
    xs.sort_unstable();
    xs.dedup();
    let mut ys: Vec<i32> = (-6000..=8000).step_by(200).collect();
    ys.extend([monitor_pos.y, 0, 1080, 1329, 2160, 2658, 3198, 3489]);
    ys.sort_unstable();
    ys.dedup();
    // Probe a coarse grid around every display configuration; the hidden window is only
    // shown after a match, so the main screen never displays the stress window.
    for &x in &xs {
        for &y in &ys {
            window.set_outer_position(PhysicalPosition::new(x, y));
            if let Some(current) = window.current_monitor() {
                let name_match = current.name() == wanted_name;
                let refresh_match =
                    wanted_refresh.is_some() && current.refresh_rate_millihertz() == wanted_refresh;
                let size_match = current.size().width == wanted_size.width
                    && current.size().height == wanted_size.height;
                if name_match || refresh_match || size_match {
                    // The hidden window was created at the main display's scale; restore the
                    // requested physical stress size on this monitor and centre it there.
                    let _ = window.request_inner_size(target_size);
                    if let Ok(before) = window.outer_position() {
                        let dx = monitor_pos.x
                            + (wanted_size.width.saturating_sub(target_size.width) / 2) as i32
                            - before.x;
                        let dy = monitor_pos.y
                            + (wanted_size.height.saturating_sub(target_size.height) / 2) as i32
                            - before.y;
                        window.set_outer_position(PhysicalPosition::new(x + dx, y + dy));
                    }
                    let current = window.current_monitor().or(Some(current));
                    eprintln!(
                        "Voxy stress window moved off main display to monitor={:?} refresh_mhz={:?} at winit ({x}, {y}) outer={:?} inner={:?}",
                        current
                            .as_ref()
                            .and_then(winit::monitor::MonitorHandle::name),
                        current
                            .as_ref()
                            .and_then(winit::monitor::MonitorHandle::refresh_rate_millihertz),
                        window.outer_position().ok(),
                        window.inner_size()
                    );
                    return current.and_then(|monitor| monitor.name());
                }
            }
        }
    }
    eprintln!(
        "Voxy window monitor {wanted:?} could not be reached; window remains on the default display"
    );
    None
}

impl VoxyApp {
    /// Applies `--window-monitor` to the hidden window right after creation.
    pub(crate) fn place_window_on_monitor_if_requested(
        &self,
        window: &Window,
        event_loop: &ActiveEventLoop,
    ) {
        let Some(wanted) = window_monitor_from_args() else {
            return;
        };
        let target_size = if self.profile.is_some() {
            PhysicalSize::new(1920, 1080)
        } else {
            PhysicalSize::new(1280, 720)
        };
        let _ = place_window_on_monitor(window, event_loop, &wanted, target_size);
    }

    /// Records current display/window placement before the profile report is written.
    pub(crate) fn record_profile_display(&self) {
        if let (Some(profile), Some(window)) = (&self.profile, &self.window) {
            record_display_info(profile, window.as_ref());
        }
    }
}

/// Records the actual monitor name/refresh and window placement in the profile report.
pub(crate) fn record_display_info(profile: &frame_profile::Profile, window: &Window) {
    let Some(monitor) = window.current_monitor() else {
        return;
    };
    let position = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(0, 0));
    let size = window.inner_size();
    eprintln!(
        "Voxy display: monitor={:?} refresh_mhz={:?} position=({}, {}) inner_size={}x{} scale={}",
        monitor.name(),
        monitor.refresh_rate_millihertz(),
        position.x,
        position.y,
        size.width,
        size.height,
        window.scale_factor()
    );
    profile.set_display_info(frame_profile::DisplayInfo {
        monitor: monitor.name().unwrap_or_else(|| "unknown".to_owned()),
        refresh_mhz: monitor.refresh_rate_millihertz().unwrap_or(0),
        window_position: [position.x, position.y],
        window_size: [size.width, size.height],
    });
}

impl VoxyApp {
    pub(crate) fn drive_presentation(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self
            .surface_retry_at
            .filter(|deadline| *deadline > Instant::now())
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            return;
        }
        let uncapped = self.graphics.present.mode().is_some()
            && self.renderer.as_ref().is_some_and(|renderer| {
                matches!(
                    renderer.configured_present_mode(),
                    wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox
                )
            });
        event_loop.set_control_flow(if uncapped {
            ControlFlow::Poll
        } else {
            ControlFlow::Wait
        });
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

impl VoxyApp {
    /// Builds the profile workload snapshot from current app/renderer state.
    pub(crate) fn profile_workload(&self) -> voxy_shell::frame_profile::VoxelWorkload {
        voxy_shell::frame_profile::VoxelWorkload {
            simulation_ticks: self.profile_completed_ticks,
            destruction_commits: self.explosion_commits,
            water_commits: self.water_commits,
            resident_chunks: self.derived_chunks.len(),
            partial_publications: self.profile_partial_publications,
            full_publications: self.profile_full_publications,
            terrain_transitions: self.profile_terrain_transitions,
            near_layers: self.terrain_layers,
            near_quads: self
                .derived_chunks
                .values()
                .map(|chunk| chunk.mesh.quad_count())
                .sum(),
            far_refresh: voxy_shell::frame_profile::FarRefreshWorkload {
                sync: self.far_refresh_sync,
                edit_commits: self.far_edit_commits,
                started: self.far_refresh_started,
                completed: self.far_refresh_completed,
                uploads: self.far_refresh_uploads,
                stale_discarded: self.far_refresh_stale,
                cancelled: self.far_refresh_cancelled,
                coalesced: self.far_refresh_coalesced,
                prepacked: self.far_refresh_prepacked,
            },
            photoreal_scale: self.photoreal_scale,
            bodycam_quality: self.bodycam_quality,
            present_requested: crate::graphics_options::present_preference_name(
                self.graphics.present,
            ),
            present_mode: self.renderer.as_ref().map_or("unknown", |renderer| {
                crate::graphics_options::present_mode_name(renderer.configured_present_mode())
            }),
            terrain: self.terrain_stats.workload(),
            near_photoreal_fast: self.near_photoreal_fast,
            vegetation_reduced: self.vegetation_reduced,
            far_lod: self
                .far_lod_metrics
                .map(|metrics| voxy_shell::frame_profile::FarWorkload {
                    layers: metrics.layers,
                    macro_candidates: metrics.macro_candidates,
                    macro_chunks: metrics.macro_chunks,
                    quads: metrics.quads,
                    opaque_quads: metrics.opaque_quads,
                    cutout_quads: metrics.cutout_quads,
                    translucent_quads: metrics.translucent_quads,
                    elided_macro_chunks: metrics.elided_macro_chunks,
                    masked_cells: metrics.masked_cells,
                    source_chunks_generated: metrics.source_chunks_generated,
                    source_chunks_resident: metrics.source_chunks_resident,
                    cache_hits: metrics.cache_hits,
                    cache_misses: metrics.cache_misses,
                    cache_entries: metrics.cache_entries,
                    cache_bytes: metrics.cache_bytes,
                    cache_volume_entries: metrics.cache_volume_entries,
                    cache_volume_bytes: metrics.cache_volume_bytes,
                }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photoreal_quality_presets_and_overrides_resolve() {
        // (scale, label, far_fast, near_fast, vegetation_reduced)
        assert_eq!(
            resolve_photoreal(None, None, false, false, false).unwrap(),
            (1.0, "full", false, false, false)
        );
        assert_eq!(
            resolve_photoreal(Some("full"), None, false, false, false).unwrap(),
            (1.0, "full", false, false, false)
        );
        assert_eq!(
            resolve_photoreal(Some("high"), None, false, false, false).unwrap(),
            (0.85, "high", false, false, false)
        );
        assert_eq!(
            resolve_photoreal(Some("balanced"), None, false, false, false).unwrap(),
            (0.75, "balanced", true, true, false)
        );
        assert_eq!(
            resolve_photoreal(Some("performance"), None, false, false, false).unwrap(),
            (0.5, "performance", true, true, true)
        );
        // Explicit scale overrides preset scale, keeping the tier's shader/veg flags.
        assert_eq!(
            resolve_photoreal(Some("balanced"), Some(0.9), false, false, false).unwrap(),
            (0.9, "balanced", true, true, false)
        );
        assert_eq!(
            resolve_photoreal(None, Some(0.75), false, false, false).unwrap(),
            (0.75, "custom", false, false, false)
        );
        // Explicit LOD toggles force features even at full scale.
        assert_eq!(
            resolve_photoreal(None, None, true, false, false).unwrap(),
            (1.0, "full", true, false, false)
        );
        assert_eq!(
            resolve_photoreal(None, None, false, true, false).unwrap(),
            (1.0, "full", false, true, false)
        );
        assert_eq!(
            resolve_photoreal(None, None, false, false, true).unwrap(),
            (1.0, "full", false, false, true)
        );
    }

    #[test]
    fn photoreal_quality_rejects_invalid_values() {
        for (quality, scale) in [
            (Some("ultra"), None),
            (Some(""), None),
            (None, Some(0.2)),
            (None, Some(1.1)),
            (Some("high"), Some(0.0)),
        ] {
            assert!(
                resolve_photoreal(quality, scale, false, false, false).is_err(),
                "quality={quality:?} scale={scale:?}"
            );
        }
        assert!(resolve_photoreal(None, Some(f32::NAN), false, false, false).is_err());
    }
}
/// `VoxyApp::default()` must keep the full-quality photoreal defaults (1.0 scale, `full`
/// quality); a derived `Default` would leave `photoreal_scale = 0.0` and an empty quality
/// label, making default/resumed apps clamp to the minimum 0.25 scale.
impl Default for VoxyApp {
    #[expect(
        clippy::too_many_lines,
        reason = "VoxyApp has 116 fields; listing each explicitly keeps the full-quality photoreal defaults"
    )]
    fn default() -> Self {
        Self {
            profile: Default::default(),
            profile_tick: Default::default(),
            profile_completed_ticks: Default::default(),
            shadow_audit: Default::default(),
            shadow_audit_samples: Default::default(),
            shadow_audit_last_tick: Default::default(),
            profile_partial_publications: Default::default(),
            profile_full_publications: Default::default(),
            profile_terrain_transitions: Default::default(),
            profile_water: Default::default(),
            profile_animation: Default::default(),
            profile_pose: Default::default(),
            graphics: Default::default(),
            terrain_radius: Default::default(),
            terrain_layers: Default::default(),
            far_lod: Default::default(),
            far_lod_metrics: Default::default(),
            far_lod_chunks: Default::default(),
            far_lod_quads: Default::default(),
            far_lod_cache: Default::default(),
            far_lod_fingerprint: Default::default(),
            far_lod_dirty: Default::default(),
            far_refresh_sync: Default::default(),
            far_refresh_started: Default::default(),
            far_refresh_completed: Default::default(),
            far_refresh_uploads: Default::default(),
            far_refresh_stale: Default::default(),
            far_refresh_cancelled: Default::default(),
            far_refresh_coalesced: Default::default(),
            far_edit_commits: Default::default(),
            far_lod_source: Default::default(),
            terrain_source: Default::default(),
            pending_terrain: Default::default(),
            pending_far_refresh: Default::default(),
            terrain_center: Default::default(),
            terrain_archive: Default::default(),
            archived_terrain: Default::default(),
            motion_compute: Default::default(),
            cuda_projectiles: Default::default(),
            cuda_character_motion: Default::default(),
            cuda_collisions: Default::default(),
            cuda_collision_ticks: Default::default(),
            cuda_vehicle_motion: Default::default(),
            startup_failure: Default::default(),
            window: Default::default(),
            renderer: Default::default(),
            presented_once: Default::default(),
            presented_frames: Default::default(),
            last_startup_outcome: Default::default(),
            surface_retry_at: Default::default(),
            actor: Default::default(),
            pending_actor_pose: Default::default(),
            actor_palette_scratch: Default::default(),
            last_update: Default::default(),
            accumulator: Default::default(),
            input: Default::default(),
            camera: Default::default(),
            actor_position: Default::default(),
            actor_yaw: Default::default(),
            character: Default::default(),
            world: Default::default(),
            native_plants: Default::default(),
            vegetation_check_frames: Default::default(),
            cursor_captured: Default::default(),
            projectiles: Default::default(),
            resident_positions: Default::default(),
            derived_chunks: Default::default(),
            dirty_chunks: Default::default(),
            camera_anchor: Default::default(),
            derivation_epoch: Default::default(),
            rebuild_pool: Default::default(),
            rebuild_pending: Default::default(),
            cuda_water: Default::default(),
            cuda_water_ticks: Default::default(),
            gpu_water: Default::default(),
            gpu_water_ticks: Default::default(),
            gpu_collisions: Default::default(),
            pending_character: Default::default(),
            pending_character_intent: Default::default(),
            pending_character_started: Default::default(),
            gpu_character_ticks: Default::default(),
            pending_vehicle: Default::default(),
            pending_vehicle_started: Default::default(),
            gpu_vehicle_ticks: Default::default(),
            pending_water: Default::default(),
            water_states: Default::default(),
            water_active: Default::default(),
            water_tick_divider: Default::default(),
            driving: Default::default(),
            vehicle: Default::default(),
            race_track: Default::default(),
            race_progress: Default::default(),
            autopilot_tick: Default::default(),
            autopilot_water_bed: Default::default(),
            autopilot_start: Default::default(),
            autopilot_initial_yaw: Default::default(),
            explosion_commits: Default::default(),
            water_commits: Default::default(),
            peak_vehicle_speed: Default::default(),
            animation_frames: Default::default(),
            autopilot_result: Default::default(),
            animal_check: Default::default(),
            animal_check_tick: Default::default(),
            animal_check_captures: Default::default(),
            companions: Default::default(),
            pet: Default::default(),
            pet_ui_elapsed: Default::default(),
            load_time_seconds: Default::default(),
            bodycam_mode: Default::default(),
            far_photoreal_fast: Default::default(),
            near_photoreal_fast: Default::default(),
            vegetation_reduced: Default::default(),
            photoreal_scale: 1.0,
            bodycam_quality: "full",
            far_refresh_prepacked: Default::default(),
            terrain_stats: Default::default(),
            pending_near_upload: Default::default(),
            clean_cam_mode: Default::default(),
            camcorder_mode: Default::default(),
            was_grounded: Default::default(),
        }
    }
}

#[cfg(test)]
mod voxy_app_default_tests {
    use super::*;

    #[test]
    fn default_preserves_full_quality_photoreal_settings() {
        let app = VoxyApp::default();
        assert_eq!(app.photoreal_scale, 1.0);
        assert_eq!(app.bodycam_quality, "full");
        assert!(!app.far_photoreal_fast);
        assert!(!app.near_photoreal_fast);
        assert!(!app.vegetation_reduced);
        assert!(!app.bodycam_mode);
        assert_eq!(app.far_refresh_prepacked, 0);
    }
}
