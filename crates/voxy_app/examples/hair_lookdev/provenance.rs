//! Provenance record for the hair studio look-dev evidence.
//!
//! Every hash is SHA-256 of raw file bytes (or git status/diff text). External
//! anatomy/HDR WIP paths are filtered from status/diff snapshots only; other
//! non-hair working-tree entries remain in the whole-tree hashes and are
//! reported separately (`non_hair_external_entries`).
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) const LOOKDEV_SOURCES: &[&str] = &[
    "crates/voxy_app/examples/hair_lookdev.rs",
    "crates/voxy_app/examples/hair_lookdev/args.rs",
    "crates/voxy_app/examples/hair_lookdev/refs.rs",
    "crates/voxy_app/examples/hair_lookdev/post.rs",
    "crates/voxy_app/examples/hair_lookdev/camera.rs",
    "crates/voxy_app/examples/hair_lookdev/metrics.rs",
    "crates/voxy_app/examples/hair_lookdev/sheet.rs",
    "crates/voxy_app/examples/hair_lookdev/provenance.rs",
    "tools/render_hair_lookdev.py",
    "tools/test_hair_lookdev.py",
    "crates/voxy_demos/src/hair_bsdf.wgsl",
    "crates/voxy_demos/src/hair_bsdf.rs",
    "crates/voxy_demos/src/hair_ribbons.wgsl",
    "crates/voxy_demos/src/hair_ribbons.rs",
    "crates/voxy_demos/src/hair_ribbons/tip_fray.rs",
    "crates/voxy_demos/src/hair_ribbons/root_tufts.rs",
    "crates/voxy_demos/src/hair_ribbon_lod.rs",
    "crates/voxy_demos/src/hair_ribbons/curves.rs",
    "crates/voxy_demos/src/hair_ribbons/density.rs",
    "crates/voxy_demos/src/hair_ribbons/emit.rs",
    "crates/voxy_demos/src/hair_ribbons/follower.rs",
    "crates/voxy_demos/src/hair_ribbons/locks.rs",
    "crates/voxy_demos/src/hair_ribbons/plait.rs",
    "crates/voxy_demos/src/hair_scalp.rs",
    "crates/voxy_demos/src/female_demo/hair_controls.rs",
    "crates/voxy_demos/src/female_scene/ribbon_view.rs",
    "crates/voxy_demos/src/hair_colour.rs",
    "crates/voxy_demos/src/hair_parameters.rs",
    "crates/voxy_demos/src/hair_generator.rs",
    "crates/voxy_demos/src/hair_generator_tied.rs",
    "crates/voxy_demos/src/hair_generator_tests.rs",
    "crates/voxy_demos/src/female_hair.rs",
    "crates/voxy_demos/src/female_hair_material.wgsl",
    "crates/voxy_demos/src/female_material.wgsl",
    "crates/voxy_demos/src/female_eyes.rs",
    "crates/voxy_demos/src/female_eye_surface.rs",
    "crates/voxy_demos/src/female_generated_eyes.rs",
    "crates/voxy_demos/src/female_face.rs",
    "crates/voxy_demos/src/female_complexion.rs",
    "crates/voxy_app/examples/hair_gallery/sheet.rs",
    "crates/voxy_render/src/scene/ribbon.rs",
    "crates/voxy_render/src/scene/ribbon.wgsl",
    "assets/characters/hair-controls.json",
    "docs/hair-photorealism.md",
    "docs/hair-ribbons.md",
    "Cargo.lock",
];

const HAIR_PREFIX: &[&str] = &[
    "crates/voxy_demos/src/hair",
    "crates/voxy_demos/src/female_material",
    "crates/voxy_demos/src/female_hair",
    "crates/voxy_demos/src/female_scene/",
    "crates/voxy_demos/src/female_demo/presentation.rs",
    "crates/voxy_demos/src/female_demo/hair_controls.rs",
    "crates/voxy_demos/src/full_model_worker.rs",
    "crates/voxy_render/src/fiber_surface",
    "crates/voxy_render/src/scene/ribbon",
    "crates/voxy_render/tests/hair",
    "crates/voxy_app/examples/hair",
    "crates/voxy_app/examples/female_render.rs",
    "assets/characters/hair",
    "docs/hair.md",
    "docs/hair-photorealism.md",
    "docs/hair-ribbons.md",
    "docs/engine-status-2026-12-12/hair",
    "tools/render_hair_lookdev.py",
    "tools/test_hair_lookdev.py",
    "tools/render_hair_gallery.py",
    "tools/render_hair_gallery_sharded.py",
    "tools/test_hair_gallery.py",
];
const EXTERNAL_WIP_PREFIXES: [&str; 4] = [
    "docs/photoreal-anatomy",
    "tools/photoreal-anatomy",
    "assets/hdr/hotel_room",
    "assets/hdr/lythwood",
];
const EXTERNAL_WIP_DIFF_PATHSPECS: [&str; 5] = [
    ":(exclude)docs/photoreal-anatomy*",
    ":(exclude)tools/photoreal-anatomy*",
    ":(exclude)assets/hdr/hotel_room*",
    ":(exclude)assets/hdr/lythwood*",
    ":(exclude)lythwood*",
];

fn is_external_wip_path(path: &str) -> bool {
    EXTERNAL_WIP_PREFIXES
        .iter()
        .any(|prefix| path.contains(prefix))
        || path.contains("lythwood")
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn utc_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = seconds / 86_400;
    let rem = seconds % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn entry(
    path: &Path,
    extra: Option<(&str, serde_json::Value)>,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let mut value = serde_json::json!({
        "path": path.to_string_lossy().replace('\\', "/"),
        "bytes": bytes.len(),
        "sha256": sha256_hex(&bytes),
    });
    if let Some((key, extra)) = extra {
        value[key] = extra;
    }
    Ok(value)
}

fn collect_outputs(out_dir: &Path) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![out_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for item in std::fs::read_dir(&dir)? {
            let path = item?.path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) == Some("references") {
                    continue;
                }
                stack.push(path);
            } else {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(name, "provenance.json" | "README.md" | "summary.json") {
                    continue;
                }
                files.push(path);
            }
        }
    }
    files.sort();
    let root = workspace_root();
    files
        .iter()
        .map(|path| {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            let mut value = entry(path, None)?;
            value["path"] = serde_json::Value::String(relative);
            Ok(value)
        })
        .collect()
}

/// Builds the look-dev provenance document.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "explicit provenance record"
)]
pub(super) fn build_provenance(
    command: &[String],
    out_dir: &Path,
    width: u32,
    height: u32,
    msaa: bool,
    adapter: &str,
    preset_inputs: &[(PathBuf, String)],
    references: &[(PathBuf, serde_json::Value)],
    configs: &[serde_json::Value],
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let root = workspace_root();
    let git = |args: &[&str]| -> Option<String> {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let head = git(&["rev-parse", "HEAD"]).map(|s| s.trim().to_owned());
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_owned());
    let raw_status = git(&["status", "--porcelain"]).unwrap_or_default();
    let mut status_lines: Vec<String> = Vec::new();
    let mut filtered = 0usize;
    for line in raw_status.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let path = line.get(3..).unwrap_or("");
        if is_external_wip_path(path) {
            filtered += 1;
        } else {
            status_lines.push(line.to_owned());
        }
    }
    let non_hair = status_lines
        .iter()
        .filter(|line| {
            !HAIR_PREFIX
                .iter()
                .any(|p| line.get(3..).unwrap_or("").starts_with(p))
        })
        .count();
    let status = if status_lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", status_lines.join("\n"))
    };
    let mut diff_args = vec!["diff", "--"];
    diff_args.extend(EXTERNAL_WIP_DIFF_PATHSPECS);
    let mut staged_args = vec!["diff", "--cached", "--"];
    staged_args.extend(EXTERNAL_WIP_DIFF_PATHSPECS);
    let diff = git(&diff_args).unwrap_or_default();
    let staged = git(&staged_args).unwrap_or_default();
    let dirty = !status.trim().is_empty() || !diff.is_empty() || !staged.is_empty();
    let binary = std::env::current_exe()
        .ok()
        .map(|p| entry(&p, None))
        .transpose()?;
    let inputs: Vec<serde_json::Value> = preset_inputs
        .iter()
        .map(
            |(path, parameters_json)| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
                entry(
                    path,
                    Some((
                        "parameters_sha256",
                        serde_json::Value::String(sha256_hex(parameters_json.as_bytes())),
                    )),
                )
            },
        )
        .collect::<Result<_, _>>()?;
    let reference_inputs: Vec<serde_json::Value> = references
        .iter()
        .map(
            |(path, meta)| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
                entry(path, Some(("license", meta.clone())))
            },
        )
        .collect::<Result<_, _>>()?;
    let sources: Vec<serde_json::Value> = LOOKDEV_SOURCES
        .iter()
        .map(
            |relative| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
                let path = root.join(relative);
                let mut value = entry(&path, None)?;
                value["path"] = serde_json::Value::String((*relative).to_owned());
                Ok(value)
            },
        )
        .collect::<Result<_, _>>()?;
    let outputs = collect_outputs(out_dir)?;
    Ok(serde_json::json!({
        "schema": "voxy.hair.lookdev.provenance.v1",
        "generated_utc": utc_timestamp(),
        "command": command,
        "adapter": adapter,
        "resolution": [width, height],
        "msaa": if msaa { 4 } else { 1 },
        "status_callout": "Stylised studio look-dev on a synthetic mannequin - NOT photorealistic; no photograph-reference validation; see docs/hair-photorealism.md. Studio post/tone is image-space presentation only and does not change geometry, shading or hair physics.",
        "post": {
            "name": "studio-v3-depth-dof (round 36); v2 round-35 portrait post kept unchanged for before/after",
            "image_space_only": true,
            "flat_grey_baseline": "untouched render with clear colour (0.11, 0.12, 0.14 linear) and no post",
            "v3": "v2 chain [flat-grey render -> linear-light hair-weighted highlight bloom + warm halation (thresholded, blurred, additive, bounded max_added) -> refined filmic tone/contrast/saturation/shoulder -> composite over procedural studio backdrop (warm key pool, cool rim, floor band/pool, 7 practical discs) Gaussian-blurred as a background layer -> vignette -> deterministic uniform grain] PLUS subject-aware depth-CoC DOF: one extra single-sample 1x Depth32Float pass per view (same renderer/geometry/camera/clear/draws) is read back, linear view depth reconstructed (near 0.01 m, far 10 m), CoC computed per pixel (focus = camera target distance; deadzone 0.22; max CoC 9 px; falloff 1.3), v2 pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc; hair-mask pixels pinned to CoC 0 and copied byte-for-byte from v2 (v3_vs_v2 hair mean_abs_diff 0, edge/HF ratio 1.000); in-focus face/eyes sharp; far background/far subject/near foreground defocused. No ray-traced lens bokeh/aperture shape/fake foreground occlusion; renderer MSAA depth is not retained (explicit extra 1x pass). No sharpening/cloning/texture synthesis/AI detail/post-space pores/HDRI/area lights/material change.",
            "dof_depth_source": "extra 1x Depth32Float pass via SceneRenderer::encode (new_msaa4 keeps 1x pipelines); RENDER_ATTACHMENT|COPY_SRC target -> MAP_READ buffer (256-byte padded rows); not the MSAA depth attachment",
            "dof_params": {"near_m": 0.01, "far_m": 10.0, "focus": "camera target distance (hair/head plane)", "deadzone_rel": 0.22, "max_coc_px": 9.0, "falloff": 1.3, "blur_sigma_per_coc": 0.45, "hair_pixels_pinned_coc_zero": true},
            "v2_round35": "round-35 portrait post without depth DOF: backdrop gradient/pool/floor/practical discs blurred as a background layer only (sigma 7 px at half res), bloom/halation, tone, vignette, grain; saved in v2/ for the 20 flat views + v2-v3-sheet.jpg only",
            "dof_proof_v2_backdrop_layer": "sharp vs blurred same synthetic backdrop layer: HF ratio 0.221, edge ratio 0.979 (round-35 background-layer blur proof)",
            "grain_seed": 1592594996u64, // 0x5EED1234, matches post::PortraitLook::default()
            "grain_amplitude_8bit": 2.0,
        },
        "best_face_path": {
            "generated_eyes": "active: FemaleEyeSurface::new(..., directional=true) generated meshes + generated sclera/iris mip textures + directional studio reflections, OFFLINE occlusion trace, legacy globes removed by partition_globes",
            "complexion": "active: female_complexion::atlas_for_parameters(&face_parameters)",
            "brows_lashes": "active: FaceFeatures brow/lash geometry in mesh_with_hair_ribbons()",
            "skin": "female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path",
            "skin_microdetail": "existing parameter-aware complexion atlas already includes pores/makeup layers (FaceParameters defaults skin_pores=1.0, skin_makeup=1.0); no new skin/eye material edits this round; no post-space pores or fake texture; generated eyes keep lid/lining geometry and corneal highlights",
            "note": "round-34 lookdev used legacy globe material + static atlas; round-35 wires generated eyes + parameter-aware atlas into hair_lookdev; round-35 v2 frames (v2/) are on the current flat render; v3 = v2 + depth-CoC DOF only; actual round-34 evidence used legacy eyes + task-196 ribbons",
        },
        "git": {
            "head": head,
            "branch": branch,
            "dirty": dirty,
            "status_sha256": sha256_hex(status.as_bytes()),
            "status_entries": status_lines.len(),
            "status_filtered_external": filtered,
            "status_filter_prefixes": EXTERNAL_WIP_PREFIXES,
            "filtered_scope": "anatomy/HDR WIP only: docs/photoreal-anatomy*, tools/photoreal-anatomy*, assets/hdr/hotel_room*, assets/hdr/lythwood*, *lythwood*",
            "non_hair_external_entries": non_hair,
            "status_scope_note": format!("status_sha256/tracked_diff_sha256 cover the whole dirty tree at finalize time: {non_hair} non-hair external working-tree entries (other agents: gameplay/editor/audio/native_player/Unity/etc.) plus round-34/35/36 hair files (ribbon/stubble/lookdev/gallery tools and docs are counted as hair); {filtered} anatomy/HDR entries filtered, 0 anatomy/HDR remain. The whole-tree snapshot may be stale after concurrent edits — run tools/render_hair_lookdev.py --refresh-only to refresh; the per-file sources/outputs hashes are authoritative for hair staleness."),
            "status": status_lines,
            "tracked_diff_sha256": sha256_hex(diff.as_bytes()),
            "tracked_diff_bytes": diff.len(),
            "staged_diff_sha256": sha256_hex(staged.as_bytes()),
            "staged_diff_bytes": staged.len(),
        },
        "binary": binary,
        "inputs": inputs,
        "references": reference_inputs,
        "sources": sources,
        "configs": configs,
        "outputs": outputs,
    }))
}

/// Minimal SHA-256 (FIPS 180-4) so provenance needs no extra crate or tool.
#[expect(
    clippy::too_many_lines,
    reason = "self-contained FIPS 180-4 round constants and compression function"
)]
pub(super) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_length = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let b = i * 4;
            *word = u32::from_be_bytes([chunk[b], chunk[b + 1], chunk[b + 2], chunk[b + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = String::with_capacity(64);
    for word in state {
        let _ = write!(out, "{word:08x}");
    }
    out
}
