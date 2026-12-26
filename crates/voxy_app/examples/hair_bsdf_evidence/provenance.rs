//! Provenance record for the hair BSDF evidence run.
//!
//! Kept in a submodule so the evidence example stays below the 1,500-line
//! limit. Every hash is SHA-256 of raw file bytes (or git status/diff text).
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Source files whose bytes determine the rendered evidence. Hashed into
/// `provenance.json` so a stale render is detectable against the tree.
const PROVENANCE_SOURCES: [&str; 29] = [
    "crates/voxy_demos/src/female_material.wgsl",
    "crates/voxy_demos/src/hair_colour.rs",
    "crates/voxy_render/src/fiber_surface.wgsl",
    "crates/voxy_render/src/fiber_surface_transfer.wgsl",
    "crates/voxy_render/src/fiber_surface_transfer_tangent.wgsl",
    "crates/voxy_demos/src/full_model_worker.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence/ab_specs.rs",
    "crates/voxy_demos/src/hair_bsdf.wgsl",
    "crates/voxy_demos/src/hair_bsdf.rs",
    "crates/voxy_demos/src/hair_bsdf_tests.rs",
    "crates/voxy_demos/src/female_hair_material.wgsl",
    "crates/voxy_demos/src/female_hair_material_tangent.wgsl",
    "crates/voxy_demos/src/female_hair.rs",
    "crates/voxy_demos/src/hair_generator.rs",
    "crates/voxy_demos/src/hair_generator_tied.rs",
    "crates/voxy_demos/src/hair_parameters.rs",
    "crates/voxy_demos/src/female_demo.rs",
    "crates/voxy_demos/src/female_demo/hair_controls.rs",
    "crates/voxy_demos/src/female_demo/presentation.rs",
    "crates/voxy_demos/src/female_scene/gpu.rs",
    "crates/voxy_demos/src/female_scene/frame.rs",
    "crates/voxy_demos/src/lib.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence/provenance.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence/legacy_base.wgsl",
    "crates/voxy_app/examples/hair_bsdf_evidence/legacy_tangent.wgsl",
    "crates/voxy_render/src/fiber_surface.rs",
    "assets/characters/hair-controls.json",
    "Cargo.lock",
];

/// External anatomy/HDR WIP paths excluded from provenance git snapshots
/// (F7): unrelated in-flight work must not make hair evidence look stale or
/// leak external paths into `git.status` / diff hashes. Hair/PLAN entries stay.
const EXTERNAL_WIP_PREFIXES: [&str; 4] = [
    "docs/photoreal-anatomy",
    "tools/photoreal-anatomy",
    "assets/hdr/hotel_room",
    "assets/hdr/lythwood",
];

/// Git pathspec excludes matching `EXTERNAL_WIP_PREFIXES` plus any `lythwood*`
/// asset; passed to `git diff` / `git diff --cached`.
const EXTERNAL_WIP_DIFF_PATHSPECS: [&str; 5] = [
    ":(exclude)docs/photoreal-anatomy*",
    ":(exclude)tools/photoreal-anatomy*",
    ":(exclude)assets/hdr/hotel_room*",
    ":(exclude)assets/hdr/lythwood*",
    ":(exclude)lythwood*",
];

/// Whether a workspace-relative path is external anatomy/HDR WIP.
fn is_external_wip_path(path: &str) -> bool {
    let path = path.trim_matches('"');
    EXTERNAL_WIP_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || path.contains("lythwood")
}

/// Filters `git status --porcelain=v1` lines, dropping external anatomy/HDR WIP
/// entries (including renames whose source or destination is external).
/// Returns `(kept_lines, filtered_count)`.
fn filter_external_status_lines(status: &str) -> (Vec<&str>, usize) {
    let mut kept = Vec::new();
    let mut filtered = 0usize;
    for line in status.lines().filter(|line| !line.is_empty()) {
        let path = line.get(3..).unwrap_or(line);
        let external = path.split(" -> ").any(is_external_wip_path);
        if external {
            filtered += 1;
        } else {
            kept.push(line);
        }
    }
    (kept, filtered)
}

fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| manifest.to_path_buf())
}

pub(super) fn commands_line() -> Vec<String> {
    std::env::args().collect()
}

fn file_entry(path: &Path, role_and_parameters: Option<(&str, String)>) -> serde_json::Value {
    let bytes = std::fs::read(path).unwrap_or_default();
    let mut entry = serde_json::json!({
        "path": path.to_string_lossy().replace('\\', "/"),
        "sha256": sha256_hex(&bytes),
        "bytes": bytes.len(),
    });
    if let Some((role, parameters_sha256)) = role_and_parameters {
        entry["role"] = serde_json::json!(role);
        entry["parameters_sha256"] = serde_json::json!(parameters_sha256);
    }
    entry
}

fn source_entry(root: &Path, relative: &str) -> serde_json::Value {
    let path = root.join(relative);
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::json!({
            "path": relative,
            "sha256": sha256_hex(&bytes),
            "bytes": bytes.len(),
        }),
        Err(_) => serde_json::json!({
            "path": relative,
            "sha256": serde_json::Value::Null,
            "bytes": 0,
            "missing": true,
        }),
    }
}

fn collect_outputs(root: &Path) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, files)?;
            } else {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.sort();
    Ok(files
        .into_iter()
        .filter(|path| {
            path.file_name().and_then(std::ffi::OsStr::to_str) != Some("provenance.json")
        })
        .map(|path| {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path).unwrap_or_default();
            serde_json::json!({
                "path": relative,
                "sha256": sha256_hex(&bytes),
                "bytes": bytes.len(),
            })
        })
        .collect())
}

/// `YYYY-MM-DDTHH:MM:SSZ` from the system clock (UTC, no external crates).
fn utc_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Builds the provenance document. Git state is read from the workspace root;
/// hashes are SHA-256 of raw file bytes (or diff/status text for the tree).
#[expect(clippy::too_many_arguments, reason = "explicit provenance record")]
pub(super) fn build_provenance(
    command: &[String],
    out_dir: &Path,
    width: u32,
    height: u32,
    msaa: bool,
    adapter: &str,
    preset_inputs: &[(PathBuf, String)],
    provenance_configs: &[serde_json::Value],
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let root = workspace_root();
    let git = |args: &[&str]| -> Option<String> {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let head = git(&["rev-parse", "HEAD"]).map(|s| s.trim().to_owned());
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_owned());
    let raw_status = git(&["status", "--porcelain"]).unwrap_or_default();
    let (status_lines, status_filtered_external) = filter_external_status_lines(&raw_status);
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
        .map(|path| file_entry(&path, None));
    let inputs: Vec<_> = preset_inputs
        .iter()
        .map(|(path, parameters_json)| {
            file_entry(
                path,
                Some(("preset", sha256_hex(parameters_json.as_bytes()))),
            )
        })
        .collect();
    let sources: Vec<_> = PROVENANCE_SOURCES
        .iter()
        .map(|relative| source_entry(&root, relative))
        .collect();
    let outputs = collect_outputs(out_dir)?;
    Ok(serde_json::json!({
        "schema": "voxy.hair.rendering.provenance.v1",
        "generated_utc": utc_timestamp(),
        "command": command,
        "adapter": adapter,
        "resolution": [width, height],
        "msaa": if msaa { 4 } else { 1 },
        "git": {
            "head": head,
            "branch": branch,
            "dirty": dirty,
            "status_sha256": sha256_hex(status.as_bytes()),
            "status_entries": status_lines.len(),
            "status_filtered_external": status_filtered_external,
            "status_filter_prefixes": EXTERNAL_WIP_PREFIXES,
            "status_filter_note": "external anatomy/HDR WIP paths (docs|tools/photoreal-anatomy*, assets/hdr/hotel_room*, assets/hdr/lythwood*, *lythwood*) are filtered from status/diff snapshots; hair, PLAN and other workspace entries are kept",
            "status": status_lines,
            "tracked_diff_sha256": sha256_hex(diff.as_bytes()),
            "tracked_diff_bytes": diff.len(),
            "staged_diff_sha256": sha256_hex(staged.as_bytes()),
            "staged_diff_bytes": staged.len(),
        },
        "binary": binary,
        "inputs": inputs,
        "sources": sources,
        "configs": provenance_configs,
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
            *word = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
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
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = String::with_capacity(64);
    for word in state {
        let _ = write!(out, "{word:08x}");
    }
    out
}
