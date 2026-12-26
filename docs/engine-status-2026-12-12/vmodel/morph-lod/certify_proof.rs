//! Reference program that produced `project/proof.lod` for the morph-LOD fixture.
//!
//! Run from the repository root, for example by copying this file to
//! `crates/voxy_model/examples/certify_morph_lod.rs` and running:
//!   cargo run --locked -p voxy_model --example certify_morph_lod
//! The output archive is deterministic (`VOXYMCD1`, 467 bytes, SHA-256
//! 9aa8e683d879187b8041e78cc0e2d445dda51555d22522f9f39226f39e7c65b3).
use std::sync::Arc;
use voxy_model::{ModelAsset, ModelGeometry, ModelLimits};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let glb = std::fs::read("docs/engine-status-2026-12-12/vmodel/morph-lod/project/base.glb")?;
    let model = ModelAsset::parse_animated(&glb, &[], ModelLimits::default())?;
    let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
        return Err("not skinned".into());
    };
    let morph = model.morph_source(0)?.ok_or("missing morph source")?;
    let names = model.morph_target_names(0)?;
    let positions: Vec<_> = mesh.vertices().iter().map(|vertex| vertex.position).collect();
    let coarse = [0_u32, 1, 2, 0, 2, 3];
    let source = voxy_render::LodSurface {
        positions: &positions,
        indices: mesh.indices(),
    };
    let approximation = voxy_render::LodSurface {
        positions: &positions,
        indices: &coarse,
    };
    let proof = voxy_render::generate_subdivided_lod_witnesses(source, approximation, 0, 100)
        .map_err(|error| format!("{error:?}"))?;
    let limits = voxy_render::MorphLodArchiveLimits {
        bytes: 16 * 1024 * 1024,
        positions: 65_536,
        levels: 8,
        indices: 1_572_864,
        cells: 262_144,
        morphs: 256,
        morph_vectors: 1_500_000,
    };
    let archive = voxy_render::encode_skinned_morph_lod_archive(
        mesh,
        &morph,
        &names,
        &[0.5; 1],
        &[voxy_render::CertifiedLodSubdivisionVariant {
            indices: coarse.to_vec(),
            source_to_variant: proof.source_to_approximation,
            variant_to_source: proof.approximation_to_source,
        }],
        limits,
    )
    .map_err(|error| format!("{error:?}"))?;
    // Verify with the same decoder before writing the fixture certificate.
    let decoded = voxy_render::decode_skinned_morph_lod_archive(
        Arc::new(mesh.clone()),
        Arc::new(morph),
        &names,
        &archive,
        limits,
    )
    .map_err(|error| format!("{error}"))?;
    let palette = model.skin_matrices(&model.skeleton.bind_pose())?;
    let frame = model.bind_frame()?;
    let weights = model.frame_weights(&frame)?;
    let bind_weights = weights.first().map_or(&[][..], Vec::as_slice);
    let prepared = decoded
        .prepare_morph(&palette, glam::Mat4::IDENTITY, bind_weights)
        .map_err(|error| format!("{error}"))?;
    println!(
        "archive={} bounds={:?} errors={:?}",
        archive.len(),
        decoded.morph_weight_bounds(),
        prepared
            .levels()
            .iter()
            .map(|level| level.object_error)
            .collect::<Vec<_>>()
    );
    std::fs::write(
        "docs/engine-status-2026-12-12/vmodel/morph-lod/project/proof.lod",
        &archive,
    )?;
    Ok(())
}
