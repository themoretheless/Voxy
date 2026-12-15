//! Window resize and incomplete authoring must never cost the user their scene.
//! Only the interactive editor may show a clearly marked preview without the
//! medium. Offline rendering, acceptance and standalone use the strict path.
use crate::{App, frame_styles::FrameStyles, panels::ResourceNotice, view_layout};
use voxy_render::{
    ComputeError,
    scene_fog::{FogSampling, validate_volume_view},
};

const VOLUMES: &str = "Enable only one fog volume.";
const SAMPLES: &str = "Reduce samples or resize the window.";
const EXTENT: &str = "Use a smaller window.";
const BUDGET: &str = "Resize the window or turn off MSAA.";

impl App {
    pub(crate) fn check_fog_preview(
        &mut self,
        size: [u32; 2],
        window: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let split = self.split_views() && size[0] >= 2;
        let Some(styles) = self.frame_styles.as_mut().filter(|s| !s.fog.is_empty()) else {
            return Ok(());
        };
        let Some(gpu) = &self.graphics else {
            return Ok(());
        };
        let other = gpu.geometry_bytes().saturating_sub(
            gpu.fog
                .as_ref()
                .map_or(0, crate::fog_draw::FogDraw::allocation_bytes),
        );
        let budget = gpu.residency_cache.geometry_budget.saturating_sub(other);
        let Some(reason) = preview_issue(
            styles,
            size,
            split,
            self.msaa4,
            budget,
            gpu.device.limits().max_storage_buffer_binding_size,
        ) else {
            return Ok(());
        };
        if !window
            || self.standalone
            || self.smoke_deadline.is_some()
            || self.replay_viewport.is_some()
            || self.panels.is_none()
        {
            return Err(format!("cannot draw fog at {}x{}: {reason}", size[0], size[1]).into());
        }
        styles.fog.clear();
        styles.fog_issue = Some(reason);
        Ok(())
    }

    pub(crate) fn fog_issue(&self) -> Option<&'static str> {
        self.frame_styles.as_ref()?.fog_issue
    }

    pub(crate) fn fog_notice(&self) -> Option<ResourceNotice> {
        let message = self.fog_issue()?;
        Some(ResourceNotice {
            lines: [
                "Fog preview unavailable".into(),
                message.into(),
                "Showing scene without fog".into(),
            ],
            retry: false,
            relink: false,
            editing: false,
            recovery: false,
            discard_recovery: false,
        })
    }
}

fn preview_issue(
    styles: &FrameStyles,
    size: [u32; 2],
    split: bool,
    msaa4: bool,
    budget: u64,
    max_binding: u64,
) -> Option<&'static str> {
    let [(_, volume, _)] = styles.fog.as_slice() else {
        return Some(VOLUMES);
    };
    let samples = styles.light.map(|_| volume.samples);
    let sampling = FogSampling { msaa4, xray: false };
    // Lower bound for a single frame. The allocator still accounts for X-ray,
    // caster draws, retained sources and GPU submissions before publishing.
    let mut bytes = styles
        .shadow
        .map_or(0, |(s, _)| u64::from(s.resolution).pow(2) * 4);
    for [_, _, w, h] in view_layout::regions(size, split) {
        if let Err(error) = validate_volume_view([w, h], max_binding, samples) {
            return Some(if error == ComputeError::WorkBudget {
                SAMPLES
            } else {
                EXTENT
            });
        }
        let pixels = u64::from(w) * u64::from(h);
        bytes += pixels * (sampling.bytes_per_pixel() + 8 + 4) + 176;
    }
    (bytes > budget).then_some(BUDGET)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DirectionalLight, EditorCamera, EditorError};
    use voxy_scene::{FogVolume, SceneGraph, Transform, extraction_schedule};

    #[test]
    fn preview_guards_unsupported_combinations_without_changing_authored_values() {
        let mut graph = SceneGraph::new(1);
        let node = graph.spawn(None, Transform::default()).unwrap();
        let fog = FogVolume {
            samples: 24,
            ..Default::default()
        };
        graph.insert_component(node, fog).unwrap();
        graph
            .insert_component(node, DirectionalLight::default())
            .unwrap();
        let mut styles = None;
        extraction_schedule()
            .unwrap()
            .run_scene(&mut graph, |_, access| {
                styles = Some(FrameStyles::prepare(&access, &EditorCamera::default(), 1)?);
                Ok::<(), EditorError>(())
            })
            .unwrap();
        let mut styles = styles.unwrap();
        let check = |styles: &FrameStyles, size, split, msaa| {
            preview_issue(
                styles,
                size,
                split,
                msaa,
                256 * 1024 * 1024,
                128 * 1024 * 1024,
            )
        };
        assert_eq!(check(&styles, [1920, 1080], false, true), None);
        assert_eq!(check(&styles, [2560, 1600], false, false), None);
        assert_eq!(check(&styles, [2560, 1600], false, true), Some(BUDGET));
        assert_eq!(check(&styles, [3840, 2160], false, false), None);
        assert_eq!(check(&styles, [5120, 2880], false, false), Some(EXTENT));
        styles.fog[0].1.samples = 128;
        assert_eq!(check(&styles, [2560, 1600], false, false), Some(SAMPLES));
        assert_eq!(check(&styles, [2560, 1600], true, false), None);
        styles.fog.push(styles.fog[0]);
        assert_eq!(check(&styles, [1280, 800], false, false), Some(VOLUMES));
        assert_eq!(
            graph.component::<FogVolume>(node).unwrap().unwrap().samples,
            24
        );
        assert!(graph.component::<EditorCamera>(node).unwrap().is_none());
    }
}
