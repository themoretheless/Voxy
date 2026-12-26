//! Multi-phase motion capture for the hair gallery.
//!
//! `dynamics::simulate_motion` performs one continuous real `FemaleDemo::advance`
//! run and stores the scene mesh at each phase. This module renders those phase
//! meshes with the shared union camera plan, records full-resolution per-phase
//! image metrics, composes compact per-preset motion strips and returns one
//! contact-sheet row (one 2x2 view composite per phase).

use super::dynamics::{
    self, MotionPhaseMetrics, MotionPresetMetrics, MotionSimulation, MotionSpec,
};
use super::sheet::ContactRow;
use super::{
    CameraPlan, CaptureContext, CaptureKind, Gpu, Options, PresetEntry, capture_views,
    contact_label, sheet,
};
use std::collections::BTreeMap;

/// Hash of the hair-only vertices (uv.x == -7): position, uv and colour.
///
/// Body/skin vertices are intentionally excluded: a 1 s motion run executes the
/// skin and hair solvers concurrently, and the body state can jitter in thread
/// reduction order across processes even though the hair groom state (guide
/// nodes, stability metrics, hair mesh) is deterministic. Rest `mesh_blake3`
/// still hashes the full mesh because rest capture performs no solver advance.
fn hair_mesh_digest(mesh: &voxy_render::SceneMesh) -> String {
    let mut hasher = blake3::Hasher::new();
    let mut count = 0u64;
    for vertex in mesh.vertices() {
        if vertex.uv[0] == -7.0 {
            hasher.update(bytemuck::cast_slice(&vertex.position));
            hasher.update(bytemuck::cast_slice(&vertex.uv));
            hasher.update(bytemuck::cast_slice(&vertex.color));
            count += 1;
        }
    }
    hasher.update(&count.to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

pub(super) struct MotionRender {
    pub metrics: MotionPresetMetrics,
    pub contact_row: ContactRow,
    pub strip: Vec<u8>,
    pub strip_width: u32,
    pub strip_height: u32,
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "capture pipeline parameters mirror the other gallery render helpers"
)]
pub(super) fn render_motion(
    gpu: &Gpu,
    options: &Options,
    background: [u8; 3],
    entry: &PresetEntry,
    simulation: MotionSimulation,
    spec: &MotionSpec,
    cameras: &CameraPlan,
    capture_images: bool,
) -> Result<MotionRender, Box<dyn std::error::Error>> {
    let Some(last_phase) = simulation.phases.last() else {
        return Err(format!("preset {}: motion simulation captured no phases", entry.id).into());
    };
    let hair_mesh_blake3 = hair_mesh_digest(&last_phase.mesh);
    let material = &simulation.material;
    let phase_inputs: Vec<(&[glam::Vec3], bool, Option<String>)> = simulation
        .phases
        .iter()
        .map(|phase| (phase.guides.as_slice(), phase.admitted, phase.error.clone()))
        .collect();
    let (stabilities, continuity, summary) = dynamics::motion_metrics(
        &simulation.baseline_guides,
        &phase_inputs,
        simulation.nodes_per_guide,
        spec.profile,
    );
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let cell_width = options.width / (2 * options.views.len().max(1)) as u32;
    let cell_height = (cell_width * options.height / options.width).max(1);
    let mut phases_out = Vec::with_capacity(simulation.phases.len());
    let mut phase_thumbs: Vec<Vec<Vec<u8>>> = Vec::with_capacity(simulation.phases.len());
    let mut contact_thumbs: Vec<Vec<u8>> = Vec::with_capacity(simulation.phases.len());
    let mut phase_labels: Vec<String> = Vec::with_capacity(simulation.phases.len());
    for (index, (phase, stability)) in simulation.phases.iter().zip(stabilities).enumerate() {
        if !capture_images {
            // Simulation-only profile (e.g. jog): stability/continuity metrics
            // are recorded, but no frames are rendered, stored or measured.
            phases_out.push(MotionPhaseMetrics {
                label: phase.spec.label.clone(),
                offset_seconds: phase.spec.offset_seconds,
                time_seconds: phase.spec.time_seconds,
                ticks: phase.spec.ticks,
                stability,
                views: BTreeMap::new(),
            });
            continue;
        }
        let ctx = CaptureContext {
            gpu,
            options,
            background,
            entry,
            material,
        };
        let captured = capture_views(
            &ctx,
            &phase.mesh,
            cameras,
            CaptureKind::Motion(spec.profile, index),
        )?;
        let (composite, _, _) =
            sheet::compose_preset_sheet(&captured.contact_thumbs, &[], cell_width, cell_height, 2);
        contact_thumbs.push(composite);
        phase_thumbs.push(captured.contact_thumbs);
        phase_labels.push(phase.spec.label.clone());
        phases_out.push(MotionPhaseMetrics {
            label: phase.spec.label.clone(),
            offset_seconds: phase.spec.offset_seconds,
            time_seconds: phase.spec.time_seconds,
            ticks: phase.spec.ticks,
            stability,
            views: captured.views,
        });
    }
    let (strip, strip_width, strip_height) = if capture_images {
        sheet::compose_motion_strip(
            &phase_thumbs,
            &view_names,
            &phase_labels,
            cell_width,
            cell_height,
        )
    } else {
        (Vec::new(), 0, 0)
    };
    let camera_infos: BTreeMap<String, super::framing::CameraInfo> = cameras
        .iter()
        .map(|(name, (_, info))| (name.clone(), *info))
        .collect();
    Ok(MotionRender {
        metrics: MotionPresetMetrics {
            admitted: simulation.admitted,
            error: simulation.error,
            start_time_seconds: spec.start_time_seconds,
            duration_seconds: spec.duration_seconds,
            hair_mesh_blake3,
            cameras: camera_infos,
            phases: phases_out,
            continuity,
            summary,
        },
        contact_row: ContactRow {
            label: contact_label(entry),
            thumbs: contact_thumbs,
        },
        strip,
        strip_width,
        strip_height,
    })
}
