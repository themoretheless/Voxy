#!/usr/bin/env python3
"""Run the hair-focused studio look-dev closeups (task-195) and write evidence.

The heavy lifting (1920x1080 4x-MSAA Metal offscreen renders via the frozen
ribbon path, image-space studio post, A/B flat-grey captures, reference boards,
metrics and provenance) is done by the Rust example
`crates/voxy_app/examples/hair_lookdev.rs`. This script:

1. converts the licensed Pexels reference JPEGs to temporary PNGs with `sips`
   (macOS; the Rust example decodes PNG only) and runs the example;
2. writes `README.md` and `summary.json`, updates `provenance.json` (adds
   README/summary + rehashes), and verifies all SHA-256 hashes, counts, scope
   fields and the evidence size budget;
3. with `--refresh-only`, skips rendering and just re-hashes sources/outputs
   and rewrites README/summary/provenance (used after documentation edits).

Only the Python standard library is required here; `sips` is used once to
convert the four reference JPEGs. The result is stylised look-dev on a synthetic
mannequin, NOT photorealistic: see docs/hair-photorealism.md.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "docs/engine-status-2026-12-12/hair/lookdev"
PRESETS = [
    "braid", "soft-waves", "high-ponytail", "bubble-ponytail", "wolf-cut",
    "chignon", "bob", "sleek-long", "curly", "ponytail-wrap",
]
VIEWS = ["back", "side", "crown", "detail", "closeup"]
MACRO_VIEWS = ["macro-braid", "macro-end", "macro-part"]
MACRO_PRESETS = ["braid", "soft-waves", "curly", "chignon", "wolf-cut"]
CROWN_MACRO_VIEW = "macro-crown"
CROWN_MACRO_PRESETS = ["sleek-long", "bubble-ponytail"]
HAIRLINE_MACRO_VIEW = "macro-hairline"
HAIRLINE_MACRO_PRESETS = ["chignon", "high-ponytail"]
FLAT_VIEWS = ["back", "closeup"]
BODY_VIEWS = {"side", "crown", "closeup", "macro-part", "macro-crown", "macro-hairline"}
HAIR_ONLY_VIEWS = {"back", "detail", "macro-braid", "macro-end"}
EXTRA_VIEWS = MACRO_VIEWS + [CROWN_MACRO_VIEW, HAIRLINE_MACRO_VIEW]
DOF_KEYS = ["chignon-macro-part", "sleek-long-macro-crown", "bubble-ponytail-macro-crown",
            "chignon-macro-hairline", "high-ponytail-macro-hairline"]
STROKE_KEYS = ["chignon-macro-part", "braid-macro-part", "chignon-crown",
               "soft-waves-macro-part", "wolf-cut-macro-part", "curly-macro-part"]
STROKE_PRIMARY = ["chignon-macro-part", "braid-macro-part", "chignon-crown"]
# Round-41 hairline/crown/parting scalp-coverage diagnostics (task-217): fixed ROIs at 1920x1080.
SCALP_CROWN = ["sleek-long-macro-crown", "bubble-ponytail-macro-crown"]
SCALP_HAIRLINE = ["chignon-macro-hairline", "high-ponytail-macro-hairline"]
SCALP_LOWER = ["chignon-macro-part-lower", "braid-macro-part-lower"]
SCALP_PARTING = ["chignon-macro-part", "braid-macro-part", "chignon-crown"]
SCALP_PRIMARY = SCALP_CROWN + SCALP_PARTING + SCALP_HAIRLINE + SCALP_LOWER
SCALP_KEYS = SCALP_PRIMARY + ["soft-waves-macro-part", "wolf-cut-macro-part", "curly-macro-part"]
SCALP_ROIS = {
    "sleek-long-macro-crown": [780, 480, 1040, 840],
    "bubble-ponytail-macro-crown": [800, 440, 1020, 850],
    "chignon-macro-part": [560, 880, 920, 1070],
    "braid-macro-part": [520, 860, 900, 1030],
    "chignon-crown": [740, 700, 960, 830],
    "soft-waves-macro-part": [518, 864, 922, 1058],
    "wolf-cut-macro-part": [518, 864, 922, 1058],
    "curly-macro-part": [518, 864, 922, 1058],
    "chignon-macro-hairline": [430, 730, 1280, 1010],
    "high-ponytail-macro-hairline": [450, 640, 1300, 980],
    "chignon-macro-part-lower": [560, 990, 920, 1070],
    "braid-macro-part-lower": [520, 960, 900, 1030],
}
# v7 before-frames kept on disk: 20 flat + 10 diag (8 old scalp/dark keys + 2 hairline macro).
V7_DIAG_KEYS = ["chignon-macro-part", "braid-macro-part", "chignon-crown", "soft-waves-macro-part",
                "wolf-cut-macro-part", "curly-macro-part", "sleek-long-macro-crown",
                "bubble-ponytail-macro-crown"] + SCALP_HAIRLINE
# ROI rectangles at 1920x1080 (must match metrics.rs STROKE_ROIS); luma thresholds/ROI px.
STROKE_ROIS = {
    "chignon-macro-part": [560, 880, 920, 1070],
    "braid-macro-part": [520, 860, 900, 1030],
    "chignon-crown": [740, 700, 960, 830],
    "soft-waves-macro-part": [518, 864, 922, 1058],
    "wolf-cut-macro-part": [518, 864, 922, 1058],
    "curly-macro-part": [518, 864, 922, 1058],
}
# Guard for the v8 primary dark<0.10 count: <= 1.25x v7 + 30 and far below the v5 pre-fix 8,085.
STROKE_MAX_RATIO = 1.25
ALL_VIEWS = VIEWS + EXTRA_VIEWS
REFERENCES = [
    ("braid", "braid-kelvin-garba-31473242.jpg", "Kelvin Garba", "Pexels 31473242"),
    ("soft-waves", "waves-alexander-mass-31052908.jpg", "Alexander Mass", "Pexels 31052908"),
    ("curly", "curly-pietro-henricky-34244334.jpg", "Pietro Henricky", "Pexels 34244334"),
    ("chignon", "updo-abubakar-mamman-38552575.jpg", "abubakar mamman", "Pexels 38552575"),
    # round-40 macro reference boards (licensed Pexels close-ups)
    ("macro-braid", "braid-burak-evlivan-29858713.jpg", "Burak Evlivan", "Pexels 29858713"),
    ("macro-curly", "curls-eric-quinones-35721587.jpg", "Eric QUINONES", "Pexels 35721587"),
    ("macro-part", "part-vurzie-kim-15576674.jpg", "Vurzie Kim", "Pexels 15576674"),
    ("macro-end", "waves-rdne-stock-project-6923472.jpg", "RDNE Stock project", "Pexels 6923472"),
]
BASE_REFERENCE_STYLES = ["braid", "soft-waves", "curly", "chignon"]
MACRO_REFERENCE_STYLES = ["macro-braid", "macro-curly", "macro-part", "macro-end"]
MACRO_REFERENCE_KEYS = ["braid-macro-braid", "curly-macro-braid", "chignon-macro-part", "soft-waves-macro-end"]
SIZE_BUDGET_MIB = (37.0, 40.0)
TOP = "docs/engine-status-2026-12-12/hair/lookdev"


def preset_views(preset: str) -> list[str]:
    """Base 5 views + 3 macro views (macro subset) + macro-crown (2 crown presets) + macro-hairline (2 hairline presets)."""
    views = VIEWS + (MACRO_VIEWS if preset in MACRO_PRESETS else [])
    if preset in CROWN_MACRO_PRESETS:
        views = views + [CROWN_MACRO_VIEW]
    if preset in HAIRLINE_MACRO_PRESETS:
        views = views + [HAIRLINE_MACRO_VIEW]
    return views


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(ROOT.resolve()))
    except ValueError:
        return str(path)


def tree_bytes(path: Path) -> int:
    return sum(p.stat().st_size for p in path.rglob("*") if p.is_file())


def evidence_files(out: Path) -> set[str]:
    """Files the manifest is expected to list: everything except provenance,
    README/summary (added at finalize) and third-party reference inputs."""
    result = set()
    for p in out.rglob("*"):
        if not p.is_file():
            continue
        r = p.relative_to(out).as_posix()
        if r in ("provenance.json", "README.md", "summary.json"):
            continue
        if r.startswith("references/"):
            continue
        result.add(r)
    return result


def convert_references(refs_dir: Path, png_dir: Path) -> int:
    sips = shutil.which("sips")
    if not sips:
        raise SystemExit("sips not found: macOS is required to convert the reference JPEGs for the Rust example")
    png_dir.mkdir(parents=True, exist_ok=True)
    count = 0
    for _, jpeg_name, _, _ in REFERENCES:
        src = refs_dir / jpeg_name
        dst = png_dir / (Path(jpeg_name).stem + ".png")
        subprocess.run([sips, "-Z", "1600", "-s", "format", "png", str(src), "--out", str(dst)],
                       check=True, capture_output=True)
        if not dst.exists():
            raise SystemExit(f"sips did not produce {dst} from {src}")
        count += 1
    return count


def run_example(out: Path, png_dir: Path | None, extra: list[str], build: bool) -> None:
    binary = ROOT / "target/release/examples/hair_lookdev"
    if build or not binary.exists():
        subprocess.run(["cargo", "build", "--release", "-p", "voxy_app", "--example", "hair_lookdev"],
                       cwd=ROOT, check=True)
    cmd = [str(binary), "--out-dir", str(out)]
    if png_dir is not None:
        cmd += ["--references-png-dir", str(png_dir)]
    cmd += extra
    print("+", " ".join(cmd), flush=True)
    subprocess.run(cmd, cwd=ROOT, check=True)


def read_metrics(out: Path) -> dict:
    return json.loads((out / "metrics.json").read_text())


def average(values: list[float]) -> float:
    return sum(values) / len(values) if values else 0.0


def write_summary(out: Path, metrics: dict, provenance: dict) -> dict:
    frames = metrics["frames"]
    macro = [f for f in frames if f["view"] in EXTRA_VIEWS]
    macro_part = [f for f in frames if f["view"] == "macro-part"]
    crown = [f for f in frames if f["view"] == CROWN_MACRO_VIEW]
    hairline = [f for f in frames if f["view"] == HAIRLINE_MACRO_VIEW]
    base = [f for f in frames if f["view"] not in EXTRA_VIEWS]
    studio = [f["studio"] for f in frames]
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    v77 = [f["v7_vs_v8"] for f in frames if "v7_vs_v8" in f]
    v7frames = [f["v7"] for f in frames if "v7" in f]
    portrait = [f["portrait_stats"] for f in frames]
    dofs = [f["dof"] for f in frames]
    per_preset = {}
    for preset in metrics["presets"]:
        rows = [f for f in frames if f["preset"] == preset]
        if not rows:
            continue
        per_preset[preset] = {
            "views": [f["view"] for f in rows],
            "frames": len(rows),
            "macro_frames": sum(1 for r in rows if r["view"] in EXTRA_VIEWS),
            "hair_pixels_mean": round(average([r["hair_pixels"] for r in rows])),
            "studio_mean_luma": round(average([r["studio"]["mean_luma"] for r in rows]), 4),
            "studio_edge_energy": round(average([r["studio"]["edge_energy"] for r in rows]), 5),
            "studio_hf_energy": round(average([r["studio"]["hf_energy"] for r in rows]), 5),
            "studio_local_contrast_8x8": round(average([r["studio"]["local_contrast_8x8"] for r in rows]), 5),
        }
    total = tree_bytes(out)
    ds = metrics["dark_stroke"]
    sc = metrics["scalp_coverage"]
    st = sc["crown_totals"]
    summary = {
        "schema": "voxy.hair.lookdev.summary.v8",
        "generated_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "status": "stylised studio look-dev on a synthetic mannequin - NOT photorealistic",
        "resolution": metrics["resolution"],
        "msaa": metrics["msaa"],
        "presets": metrics["presets"],
        "views": metrics["views"],
        "macro_views": metrics["macro_views"],
        "macro_presets": metrics["macro_presets"],
        "crown_macro_views": metrics.get("crown_macro_views"),
        "crown_macro_presets": metrics.get("crown_macro_presets"),
        "hairline_macro_views": metrics.get("hairline_macro_views"),
        "hairline_macro_presets": metrics.get("hairline_macro_presets"),
        "flat_views": metrics["flat_views"],
        "hair_only_views": sorted(HAIR_ONLY_VIEWS),
        "body_included_views": sorted(BODY_VIEWS),
        "frames": len(frames),
        "base_frames": len(base),
        "macro_frames": len([f for f in frames if f["view"] in MACRO_VIEWS]),
        "crown_frames": len(crown),
        "hairline_frames": len(hairline),
        "extra_frames": len(macro),
        "ab_flat_pairs": len(ab),
        "v7_frames": len(v7frames),
        "v7_diag_frames": len(V7_DIAG_KEYS),
        "v7_v8_pairs": len(v77),
        "reference_boards": len(metrics["references"]),
        "base_reference_boards": len([r for r in metrics["references"] if r.get("kind") == "base"]),
        "macro_reference_boards": len([r for r in metrics["references"] if r.get("kind") == "macro"]),
        "total_bytes": total,
        "total_mib": round(total / 1048576, 2),
        "size_budget_mib": list(SIZE_BUDGET_MIB),
        "size_budget_note": "raised from 30-36 (round 36) to 34-40 (round 37), 36-40 (round 38), 37-40 (round 39); still 37-40 MiB for round 41: 69 frames (50 base + 15 macro + 2 crown + 2 hairline macro), 30 v7-before frames (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline before), 10 depth/CoC maps (5 keys), 8 boards, 6 sheets; task-217 target <= ~40 MiB, prefer 38-39.5",
        "post_versions": {
            "flat_grey": "untouched render; clear (0.11,0.12,0.14) linear; no post",
            "v7_round40_evidence": "round-40 v7 frames on task-213 sources kept in v7/ (20 flat + 8 scalp/dark-stroke diagnostic frames + 2 hairline-macro before-frames captured with the round-40 v7 sources + the new macro-hairline camera = camera-only addition, same post/lighting) for the JPEG-domain v7->v8 source-change comparison and scalp/hairline/dark-stroke before/after; same post parameters as v8",
            "v8_round41": "frames/ = round-36 v3 post chain unchanged (portrait post + depth-CoC DOF) on task-216 frozen sources (cluster-bias fix + denser seam/front stubble + baby-hair wisps + extended hairline shadow; task-213 scalp root-shadow/two-scale crown + task-210 body-skin UV/iris-branch fixes retained; hair guide topology unchanged per task-216) + 15 macro frames + 2 crown macro frames + 2 NEW hairline macro frames (chignon, high-ponytail) + extended scalp_coverage (12 fixed ROIs incl hairline + front-hairline/lower-part) + dark_stroke non-regression; round-38/39/40 source polish unchanged from corrected notes",
        },
        "aggregate": {
            "studio_mean_luma": round(average([s["mean_luma"] for s in studio]), 4),
            "studio_edge_energy": round(average([s["edge_energy"] for s in studio]), 5),
            "studio_hf_energy": round(average([s["hf_energy"] for s in studio]), 5),
            "studio_local_contrast_8x8": round(average([s["local_contrast_8x8"] for s in studio]), 5),
            "ab_mean_luma_delta_pct": round(average([a["mean_luma_delta_pct"] for a in ab]), 3),
            "ab_edge_energy_ratio": round(average([a["edge_energy_ratio"] for a in ab]), 4),
            "ab_hf_energy_ratio": round(average([a["hf_energy_ratio"] for a in ab]), 4),
            "ab_note": "flat -> v8 (portrait post + depth-CoC DOF) on the hair mask over the 20 flat views; presentation only, no geometry/shading/detail added",
            "v7_v8_note": "round-40 v7 evidence JPEG (task-213 sources, q91 base/q83 macro) vs round-41 v8 JPEG (task-216 sources, same q91 base/q83 macro) on the 20 flat views: a JPEG-domain SOURCE-CHANGE comparison (task-216 crown/whorl stubble + scalp occlusion/tint changes; same quality settings), NOT a post A/B (post parameters are identical in v7 and v8). Positive deltas are not quality scores.",
            "v7_v8_hair_mean_luma_delta_pct": round(average([v["hair"]["mean_luma_delta_pct"] for v in v77]), 4) if v77 else None,
            "v7_v8_hair_edge_energy_ratio": round(average([v["hair"]["edge_energy_ratio"] for v in v77]), 4) if v77 else None,
            "v7_v8_hair_hf_energy_ratio": round(average([v["hair"]["hf_energy_ratio"] for v in v77]), 4) if v77 else None,
            "v7_v8_hair_mean_abs_diff_8bit": round(average([v["hair"]["mean_abs_diff_8bit"] for v in v77]), 3) if v77 else None,
            "v7_v8_hair_mean_abs_diff_8bit_range": ([round(min(v["hair"]["mean_abs_diff_8bit"] for v in v77), 3), round(max(v["hair"]["mean_abs_diff_8bit"] for v in v77), 3)] if v77 else None),
            "v7_v8_background_mean_abs_diff_8bit": round(average([v["background"]["mean_abs_diff_8bit"] for v in v77]), 3) if v77 else None,
            "v7_v8_background_edge_energy_ratio": round(average([v["background"]["edge_energy_ratio"] for v in v77]), 4) if v77 else None,
            "v7_v8_background_hf_energy_ratio": round(average([v["background"]["hf_energy_ratio"] for v in v77]), 4) if v77 else None,
            "v7_mean_luma": round(average([s["mean_luma"] for s in v7frames]), 4),
            "v7_edge_energy": round(average([s["edge_energy"] for s in v7frames]), 5),
            "v7_hf_energy": round(average([s["hf_energy"] for s in v7frames]), 5),
            "macro_studio_mean_luma": round(average([f["studio"]["mean_luma"] for f in macro]), 4),
            "macro_studio_edge_energy": round(average([f["studio"]["edge_energy"] for f in macro]), 5),
            "macro_studio_hf_energy": round(average([f["studio"]["hf_energy"] for f in macro]), 5),
            "macro_hair_pixels_mean": round(average([f["hair_pixels"] for f in macro])),
            "crown_studio_mean_luma": round(average([f["studio"]["mean_luma"] for f in crown]), 4) if crown else None,
            "crown_studio_edge_energy": round(average([f["studio"]["edge_energy"] for f in crown]), 5) if crown else None,
            "crown_hair_pixels_mean": round(average([f["hair_pixels"] for f in crown])) if crown else None,
            "crown_camera_distance_m_range": [round(min(f["camera"]["distance_m"] for f in crown), 3), round(max(f["camera"]["distance_m"] for f in crown), 3)] if crown else None,
            "crown_non_hair_subject_pixels_blurred_total": sum(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in crown),
            "macro_part_non_hair_subject_pixels_blurred_range": ([min(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in macro_part), max(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in macro_part)] if macro_part else None),
            "macro_camera_distance_m_range": [round(min(f["camera"]["distance_m"] for f in macro), 3), round(max(f["camera"]["distance_m"] for f in macro), 3)],
            "macro_fov_deg": macro[0]["camera"]["fov_deg"] if macro else None,
            "bloom_highlight_pixels_sum": sum(int(p["highlight_pixels"]) for p in portrait),
            "bloom_highlight_pixels_frames_with_any": sum(1 for p in portrait if p["highlight_pixels"] > 0),
            "bloom_added_mean_8bit_mean": round(average([p["bloom_added_mean_8bit"] for p in portrait]), 4),
            "bloom_added_max_8bit_max": round(max(p["bloom_added_max_8bit"] for p in portrait), 3),
            "dof_frames_with_depth": len(dofs),
            "dof_hair_pixels_blurred_total": sum(int(d["hair_pixels_blurred"]) for d in dofs),
            "dof_pixels_blurred_mean": round(average([d["pixels_blurred"] for d in dofs]), 1),
            "dof_background_pixels_blurred_total": sum(int(d["background_pixels_blurred"]) for d in dofs),
            "dof_non_hair_subject_pixels_blurred_total": sum(int(d["non_hair_subject_pixels_blurred"]) for d in dofs),
            "dof_focus_m_range": [round(min(d["focus_m"] for d in dofs), 3), round(max(d["focus_m"] for d in dofs), 3)],
            "dof_depth_min_m_min": round(min(d["depth_range_m"][0] for d in dofs), 3),
            "dof_hair_protection_note": "every frame (69/69) has dof.hair_pixels_blurred = 0: hair-mask pixels are pinned to CoC 0 before JPEG encoding; depth-CoC only defocuses background, far non-hair subject and near foreground. DOF caveat: hair-only macros (macro-braid/macro-end) blur only the empty clear-colour gradient (no real backdrop); macro-part, macro-crown and base head/backdrop views have a real backdrop; macro-part non-hair subject blur is 0-149 px (head/scalp essentially sharp); macro-crown is head-included top view (far head rim defocused); macro-hairline is head-included front hairline/temple: real backdrop defocused (1.1-1.3 M px), face/forehead in focus (non-hair subject blur 0 px). Round-36 raw-RGBA v2->v3 proof: hair mean_abs_diff 0.0, edge/HF ratio 1.000; shipped q94 JPEGs then showed only block-edge bleed (5.11% hair-mask px, max 11/255, 0 after eroding 8 px).",
            "dark_stroke_primary_totals": ds.get("primary_totals"),
            "dark_stroke_verdict": ds.get("verdict"),
            "scalp_crown_totals": st,
            "scalp_hairline_totals": sc.get("hairline_totals"),
            "scalp_lower_totals": sc.get("lower_totals"),
            "scalp_primary_totals": sc.get("primary_totals"),
            "scalp_all_totals": sc.get("all_totals"),
            "scalp_verdict": sc.get("verdict"),
        },
        "dark_stroke": ds,
        "scalp_coverage": sc,
        "dof_proof_v8": metrics["post"]["dof_v8"],
        "dof_proof_v2_backdrop_layer": metrics["post"]["dof_proof_v2_backdrop_layer"],
        "skin_microdetail_verification": metrics["best_face_path"]["skin_microdetail"],
        "best_face_path": metrics["best_face_path"],
        "per_preset": per_preset,
        "determinism": metrics["determinism"],
        "references": [
            {"style": r["style"], "kind": r.get("kind", "base"), "render_key": r["render_key"], "reference_file": r["reference_file"],
             "author": r["author"], "source_url": r["source_url"], "license": r["license"], "board": r["board"]}
            for r in metrics["references"]
        ],
        "post": metrics["post"],
        "scope": {
            "anatomy_hdr_filtered": provenance["git"]["status_filtered_external"],
            "non_hair_external_entries": provenance["git"]["non_hair_external_entries"],
            "evidence_matches_current_tree": True,
            "note": "provenance sources/outputs/inputs are hashed against the current tree at finalize time; whole-tree git status/diff hashes also include non-hair external entries and are not hair-only; the snapshot may go stale after concurrent edits (use --refresh-only)",
        },
        "honesty": "docs/hair-photorealism.md; studio v8 post (incl. depth-CoC DOF) does not change geometry/physics and is not photorealism evidence; v8=round-36 post unchanged + task-216 cluster-bias fix/denser seam+front stubble/baby-hair wisps/extended hairline shadow + task-213/task-210 fixes retained + scalp_coverage diagnostics (crown/parting/hairline pink reduced, not fixed)",
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    return summary


def update_provenance(out: Path, refresh_only: bool) -> dict:
    """Rehash sources/outputs/inputs/git and add README/summary to outputs."""
    prov_path = out / "provenance.json"
    prov = json.loads(prov_path.read_text())
    for s in prov["sources"]:
        p = ROOT / s["path"]
        if not p.exists():
            raise SystemExit(f"provenance source missing: {s['path']}")
        s["bytes"] = p.stat().st_size
        s["sha256"] = sha256(p)
    for i in prov["inputs"]:
        p = ROOT / i["path"] if not Path(i["path"]).is_absolute() else Path(i["path"])
        i["bytes"] = p.stat().st_size
        i["sha256"] = sha256(p)
    for r in prov.get("references", []):
        p = ROOT / r["path"] if not Path(r["path"]).is_absolute() else Path(r["path"])
        r["bytes"] = p.stat().st_size
        r["sha256"] = sha256(p)
    files = evidence_files(out)
    out_prefix = out.relative_to(ROOT).as_posix() if out.is_relative_to(ROOT) else str(out)
    outputs = []
    for path in sorted(files):
        full = out / path
        outputs.append({"path": f"{out_prefix}/{path}", "bytes": full.stat().st_size, "sha256": sha256(full)})
    for extra in ("README.md", "summary.json"):
        full = out / extra
        if full.exists():
            outputs.append({"path": f"{out_prefix}/{extra}", "bytes": full.stat().st_size, "sha256": sha256(full)})
    prov["outputs"] = sorted(outputs, key=lambda o: o["path"])
    from_scope = prov["git"].get("filtered_scope")
    def git(*args: str) -> str:
        r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
        return r.stdout if r.returncode == 0 else ""
    raw_status = git("status", "--porcelain")
    ext = ("docs/photoreal-anatomy", "tools/photoreal-anatomy", "assets/hdr/hotel_room", "assets/hdr/lythwood", "lythwood")
    kept, filtered = [], 0
    for line in raw_status.splitlines():
        if not line.strip():
            continue
        path = line[3:]
        if any(x in path for x in ext):
            filtered += 1
        else:
            kept.append(line)
    hair_prefix = ("crates/voxy_demos/src/hair", "crates/voxy_demos/src/female_material", "crates/voxy_demos/src/female_hair",
                   "crates/voxy_demos/src/female_scene/", "crates/voxy_demos/src/female_demo/presentation.rs", "crates/voxy_demos/src/female_demo/hair_controls.rs",
                   "crates/voxy_demos/src/full_model_worker.rs", "crates/voxy_render/src/fiber_surface",
                   "crates/voxy_render/src/scene/ribbon", "crates/voxy_render/tests/hair", "crates/voxy_app/examples/hair",
                   "crates/voxy_app/examples/female_render.rs", "assets/characters/hair", "docs/hair.md",
                   "docs/hair-photorealism.md", "docs/engine-status-2026-12-12/hair", "docs/hair-ribbons.md",
                   "tools/render_hair_lookdev.py", "tools/test_hair_lookdev.py",
                   "tools/render_hair_gallery.py", "tools/render_hair_gallery_sharded.py",
                   "tools/test_hair_gallery.py")
    non_hair = sum(1 for line in kept if not line[3:].startswith(hair_prefix))
    status = "\n".join(kept) + ("\n" if kept else "")
    diff = git("diff", "--", ":(exclude)docs/photoreal-anatomy*", ":(exclude)tools/photoreal-anatomy*",
               ":(exclude)assets/hdr/hotel_room*", ":(exclude)assets/hdr/lythwood*", ":(exclude)lythwood*")
    staged = git("diff", "--cached", "--", ":(exclude)docs/photoreal-anatomy*", ":(exclude)tools/photoreal-anatomy*",
                 ":(exclude)assets/hdr/hotel_room*", ":(exclude)assets/hdr/lythwood*", ":(exclude)lythwood*")
    g = prov["git"]
    g.update({
        "head": git("rev-parse", "HEAD").strip(),
        "branch": git("rev-parse", "--abbrev-ref", "HEAD").strip(),
        "dirty": bool(status.strip() or diff or staged),
        "status_sha256": hashlib.sha256(status.encode()).hexdigest(),
        "status_entries": len(kept),
        "status_filtered_external": filtered,
        "non_hair_external_entries": non_hair,
        "status": kept,
        "tracked_diff_sha256": hashlib.sha256(diff.encode()).hexdigest(),
        "tracked_diff_bytes": len(diff),
        "staged_diff_sha256": hashlib.sha256(staged.encode()).hexdigest(),
        "staged_diff_bytes": len(staged),
    })
    g["status_scope_note"] = (
        f"status_sha256/tracked_diff_sha256 cover the whole dirty tree at finalize time: {non_hair} non-hair external "
        f"working-tree entries (other agents: gameplay/editor/audio/native_player/Unity/etc.) plus round-34/35 hair "
        f"files (ribbon/lookdev/gallery tools and docs are counted as hair); {filtered} anatomy/HDR entries filtered, "
        "0 anatomy/HDR remain. The whole-tree snapshot may be stale after concurrent edits — run "
        "tools/render_hair_lookdev.py --refresh-only to refresh; per-file sources/outputs hashes are authoritative "
        "for hair staleness.")
    if from_scope:
        g["filtered_scope"] = from_scope
    prov["hash_refresh_utc"] = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    prov["refresh_mode"] = "refresh_only (docs/formatting edits after render; pixels/inputs unchanged; rebuilt binary would be byte-different but semantically identical)" if refresh_only else "full render"
    prov_path.write_text(json.dumps(prov, indent=1) + "\n")
    return prov


def selfcheck(out: Path, verbose: bool = True) -> tuple[bool, list[str], dict]:
    errors: list[str] = []
    prov = json.loads((out / "provenance.json").read_text())
    metrics = read_metrics(out)
    summary = json.loads((out / "summary.json").read_text())
    stale = [s["path"] for s in prov["sources"] if not (ROOT / s["path"]).exists() or sha256(ROOT / s["path"]) != s["sha256"]]
    if stale:
        errors.append(f"sources stale vs current tree: {stale}")
    disk = evidence_files(out)
    listed = {}
    for o in prov["outputs"]:
        p = ROOT / o["path"] if not Path(o["path"]).is_absolute() else Path(o["path"])
        r = p.name if p.parent == out else p.relative_to(out).as_posix()
        listed[r] = o
    expected = disk | {"README.md", "summary.json"}
    if set(listed) != expected:
        errors.append(f"output manifest mismatch: missing={sorted(expected - set(listed))} unlisted={sorted(set(listed) - expected)}")
    for r in sorted(set(listed) & expected):
        p = out / r
        if not p.exists():
            errors.append(f"missing output {r}")
            continue
        if sha256(p) != listed[r]["sha256"] or p.stat().st_size != listed[r]["bytes"]:
            errors.append(f"output hash/size mismatch {r}")
    for i in prov["inputs"]:
        p = ROOT / i["path"]
        if not p.exists() or sha256(p) != i["sha256"]:
            errors.append(f"preset input stale {i['path']}")
    for r in prov["references"]:
        p = ROOT / r["path"]
        if not p.exists() or sha256(p) != r["sha256"]:
            errors.append(f"reference input stale {r['path']}")
    presets = metrics["presets"]
    views = metrics["views"]
    frames = metrics["frames"]
    if len(presets) < 8:
        errors.append(f"only {len(presets)} presets (<8)")
    if views != VIEWS:
        errors.append(f"base views mismatch: {views}")
    if metrics.get("macro_views") != MACRO_VIEWS or metrics.get("macro_presets") != MACRO_PRESETS:
        errors.append(f"macro views/presets mismatch: {metrics.get('macro_views')} {metrics.get('macro_presets')}")
    if metrics.get("crown_macro_views") != [CROWN_MACRO_VIEW] or metrics.get("crown_macro_presets") != CROWN_MACRO_PRESETS:
        errors.append(f"crown macro views/presets mismatch: {metrics.get('crown_macro_views')} {metrics.get('crown_macro_presets')}")
    if metrics.get("hairline_macro_views") != [HAIRLINE_MACRO_VIEW] or metrics.get("hairline_macro_presets") != HAIRLINE_MACRO_PRESETS:
        errors.append(f"hairline macro views/presets mismatch: {metrics.get('hairline_macro_views')} {metrics.get('hairline_macro_presets')}")
    expected_total = sum(len(preset_views(p)) for p in presets)
    if len(frames) != expected_total:
        errors.append(f"frame count {len(frames)} != {expected_total} (50 base + 15 macro + 2 crown macro + 2 hairline macro)")
    by_key = {(f["preset"], f["view"]): f for f in frames}
    for p in presets:
        for v in preset_views(p):
            if (p, v) not in by_key:
                errors.append(f"missing frame record {p}-{v}")
            if not (out / "frames" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing frame {p}-{v}")
        for v in FLAT_VIEWS:
            if not (out / "ab-flat" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing flat A/B frame {p}-{v}")
            if not (out / "v7" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing round-40 v7 frame {p}-{v}")
    for key in V7_DIAG_KEYS:
        if not (out / "v7" / f"{key}.jpg").is_file():
            errors.append(f"missing v7 scalp/dark-stroke/hairline diagnostic before-frame v7/{key}.jpg")
    for p in presets:
        if p not in MACRO_PRESETS:
            for v in MACRO_VIEWS:
                if (p, v) in by_key:
                    errors.append(f"macro view present for non-macro preset {p}-{v}")
        if p in CROWN_MACRO_PRESETS:
            if (p, CROWN_MACRO_VIEW) not in by_key:
                errors.append(f"missing crown macro frame {p}-{CROWN_MACRO_VIEW}")
        elif (p, CROWN_MACRO_VIEW) in by_key:
            errors.append(f"crown macro view present for non-crown preset {p}-{CROWN_MACRO_VIEW}")
        if p in HAIRLINE_MACRO_PRESETS:
            if (p, HAIRLINE_MACRO_VIEW) not in by_key:
                errors.append(f"missing hairline macro frame {p}-{HAIRLINE_MACRO_VIEW}")
        elif (p, HAIRLINE_MACRO_VIEW) in by_key:
            errors.append(f"hairline macro view present for non-hairline preset {p}-{HAIRLINE_MACRO_VIEW}")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v7-v8-sheet.jpg", "macro-contact-sheet.jpg", "crown-contact-sheet.jpg", "hairline-contact-sheet.jpg"):
        if not (out / sheet).is_file():
            errors.append(f"missing {sheet}")
    for key in DOF_KEYS:
        for kind in ("depth", "coc"):
            if not (out / "dof" / f"{kind}-{key}.jpg").is_file():
                errors.append(f"missing DOF diagnostic dof/{kind}-{key}.jpg")
    if len(metrics["references"]) != len(REFERENCES):
        errors.append(f"reference boards {len(metrics['references'])} != {len(REFERENCES)}")
    by_style = {r["style"]: r for r in metrics["references"]}
    for style, _, _, _ in REFERENCES:
        if style not in by_style:
            errors.append(f"missing reference record {style}")
        elif not (out / "reference-boards" / f"board-{style}.jpg").is_file():
            errors.append(f"missing reference board {style}")
    if sorted(r["style"] for r in metrics["references"] if r.get("kind") == "base") != sorted(BASE_REFERENCE_STYLES):
        errors.append("base reference board styles mismatch")
    if sorted(r["style"] for r in metrics["references"] if r.get("kind") == "macro") != sorted(MACRO_REFERENCE_STYLES):
        errors.append("macro reference board styles mismatch")
    for key in MACRO_REFERENCE_KEYS:
        if not any(r.get("kind") == "macro" and r.get("render_key") == key for r in metrics["references"]):
            errors.append(f"macro reference render_key missing: {key}")
    for r in metrics["references"]:
        if r.get("kind") == "macro":
            if r["render_key"] not in {f"{p}-{v}" for p in MACRO_PRESETS for v in MACRO_VIEWS}:
                errors.append(f"macro reference {r['style']} render_key not a macro frame: {r['render_key']}")
            if "NOT A CALIBRATED MATCH" not in r.get("note", ""):
                errors.append(f"macro reference {r['style']} lacks NOT A CALIBRATED MATCH note")
    det = metrics.get("determinism") or {}
    for key in ("flat_bytes_identical", "studio_bytes_identical"):
        if det.get(key) is not True:
            errors.append(f"determinism check failed: {key} in {det}")
    if det.get("studio_post") != "studio-v8-depth-dof-macros":
        errors.append(f"determinism studio_post not v8: {det.get('studio_post')}")
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    if len(ab) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"ab pairs {len(ab)} != {len(presets)*len(FLAT_VIEWS)}")
    for row in ab:
        if abs(row["mean_luma_delta_pct"]) > 25.0:
            errors.append(f"unexpected A/B luma shift {row['mean_luma_delta_pct']}")
        if not (0.7 <= row["edge_energy_ratio"] <= 1.4 and 0.7 <= row["hf_energy_ratio"] <= 1.6):
            errors.append(f"post unexpectedly changes detail energies: edge={row['edge_energy_ratio']} hf={row['hf_energy_ratio']}")
    v77 = [f["v7_vs_v8"] for f in frames if "v7_vs_v8" in f]
    if len(v77) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"v7->v8 pairs {len(v77)} != {len(presets)*len(FLAT_VIEWS)}")
    if len([f for f in frames if "v7" in f]) != len(presets) * len(FLAT_VIEWS):
        errors.append("v7 before-frame records count wrong")
    for v in v77:
        if v["hair"]["mean_abs_diff_8bit"] <= 0.05 and v["background"]["mean_abs_diff_8bit"] <= 0.05:
            errors.append("v7->v8 source-change comparison shows no change")
        for k in ("edge_energy_ratio", "hf_energy_ratio"):
            if not (0.2 <= v["hair"][k] <= 3.0):
                errors.append(f"v7->v8 hair {k} out of sane range: {v['hair'][k]}")
            # background: v7 defocused backdrop edge energy is ~0.00027, so the ratio is noisy
            # (up to ~3.2x on back views); allow a broad ratio AND require tiny absolute energy.
            if not (0.2 <= v["background"][k] <= 4.5):
                errors.append(f"v7->v8 background {k} out of sane range: {v['background'][k]}")
        bv2 = v["background"].get("v2", {})
        if bv2.get("edge_energy", 0.0) > 0.003 or bv2.get("hf_energy", 0.0) > 0.003:
            errors.append(f"v7->v8 background absolute edge/hf energy not tiny: {bv2.get('edge_energy')}/{bv2.get('hf_energy')}")
    dofs = [f["dof"] for f in frames]
    if sum(int(d["hair_pixels_blurred"]) for d in dofs) != 0:
        errors.append("DOF stats report blurred hair pixels")
    if sum(int(d["pixels_blurred"]) for d in dofs) <= 0:
        errors.append("DOF stats report no blurred pixels")
    if any("Depth32Float" not in d.get("depth_source", "") for d in dofs):
        errors.append("depth source not recorded as Depth32Float pass")
    if any(abs(d["focus_m"] - f["camera"]["distance_m"]) > 0.01 for d, f in zip(dofs, frames)):
        errors.append("DOF focus does not match camera target distance")
    if sum(int(d["non_hair_subject_pixels_blurred"]) for d in dofs) <= 0:
        errors.append("no out-of-focus non-hair subject pixels")
    macro = [f for f in frames if f["view"] in EXTRA_VIEWS]
    if len(macro) != len(MACRO_PRESETS) * len(MACRO_VIEWS) + len(CROWN_MACRO_PRESETS) + len(HAIRLINE_MACRO_PRESETS):
        errors.append(f"extra macro frames {len(macro)} != 15+2+2")
    for f in macro:
        if not (0.09 <= f["camera"]["distance_m"] <= 1.15):
            errors.append(f"{f['key']}: macro camera not close ({f['camera']['distance_m']} m)")
        if f["camera"]["fov_deg"] > 25.0:
            errors.append(f"{f['key']}: macro fov too wide ({f['camera']['fov_deg']})")
        head_included = f["view"] in ("macro-part", "macro-crown", "macro-hairline")
        if f["hair_only_render"] != (not head_included):
            errors.append(f"{f['key']}: macro body inclusion wrong (hair_only={f['hair_only_render']})")
        if f["dof"]["pixels_blurred"] <= 0:
            errors.append(f"{f['key']}: macro has no blurred pixels")
        if f["view"] == "macro-part":
            if f["dof"]["background_pixels_blurred"] <= 0:
                errors.append(f"{f['key']}: macro-part real backdrop not defocused")
            if f["dof"]["non_hair_subject_pixels_blurred"] > 200:
                errors.append(f"{f['key']}: macro-part head/scalp unexpectedly defocused ({f['dof']['non_hair_subject_pixels_blurred']} px)")
        if f["view"] == "macro-crown":
            if f["dof"]["background_pixels_blurred"] <= 0:
                errors.append(f"{f['key']}: crown macro real backdrop not defocused")
            if f["dof"]["non_hair_subject_pixels_blurred"] <= 0:
                errors.append(f"{f['key']}: crown macro should be head-included (no non-hair subject pixels blurred)")
        if f["view"] == "macro-hairline":
            if f["dof"]["background_pixels_blurred"] <= 0:
                errors.append(f"{f['key']}: hairline macro real backdrop not defocused")
            if f["dof"]["non_hair_subject_pixels_blurred"] > 200:
                errors.append(f"{f['key']}: hairline macro face/forehead unexpectedly defocused ({f['dof']['non_hair_subject_pixels_blurred']} px)")
            if not (0.26 <= f["camera"]["distance_m"] <= 0.50):
                errors.append(f"{f['key']}: hairline macro distance {f['camera']['distance_m']} outside ~0.3-0.45 m")
            if f["hair_pixels"] < 300_000:
                errors.append(f"{f['key']}: hairline macro hair coverage too low ({f['hair_pixels']})")
        if f["hair_pixels"] < 100_000:
            errors.append(f"{f['key']}: macro hair coverage too low ({f['hair_pixels']})")
    if sum(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in macro if f["view"] == "macro-part") <= 0:
        errors.append("macro-part has no blurred non-hair subject pixels (far scalp/crown)")
    # ---- Round-40 dark-stroke non-regression: v7 is the post-fix baseline (v5 pre-fix 8085)
    ds = metrics.get("dark_stroke", {})
    if not isinstance(ds, dict) or "results" not in ds:
        errors.append("missing dark_stroke diagnostics")
    else:
        if sorted(ds.get("keys", [])) != sorted(STROKE_KEYS):
            errors.append(f"dark_stroke keys mismatch: {ds.get('keys')}")
        if ds.get("primary_keys") != STROKE_PRIMARY:
            errors.append(f"dark_stroke primary keys mismatch: {ds.get('primary_keys')}")
        res = ds["results"]
        for key in STROKE_KEYS:
            if key not in res:
                errors.append(f"dark_stroke missing result for {key}")
                continue
            b, a = res[key]["before_v7"], res[key]["after_v8"]
            if b["pixels"] <= 0 or a["pixels"] <= 0:
                errors.append(f"dark_stroke {key}: empty ROI")
            if res[key]["roi"] != [STROKE_ROIS[key][0], STROKE_ROIS[key][1], STROKE_ROIS[key][2], STROKE_ROIS[key][3]]:
                errors.append(f"dark_stroke {key}: ROI mismatch")
        pt = ds.get("primary_totals", {})
        pb = pt.get("before_v7", {}).get("dark_lt_010", 0)
        pa = pt.get("after_v8", {}).get("dark_lt_010", 0)
        run_b = pt.get("before_v7", {}).get("dark_run_max_px", 0)
        run_a = pt.get("after_v8", {}).get("dark_run_max_px", 0)
        band_ok = run_a <= max(run_b * 3 // 2 + 10, 60)
        if pb <= 0:
            errors.append("dark_stroke primary v7 <0.10 count missing/zero")
        if pa > 0.30 * 8085:
            errors.append(f"dark_stroke primary <0.10 after v8 too high vs v5 pre-fix baseline 8085: {pa}")
        if not band_ok:
            errors.append(f"dark_stroke: new continuous dark band? longest run {run_b}->{run_a} px")
        verdict_l = ds.get("verdict", "").lower()
        if pa <= pb * 1.15:
            if "remains gone" not in verdict_l or "no new black band" not in verdict_l:
                errors.append(f"dark_stroke verdict does not state remains gone/no new black band: {ds.get('verdict')}")
        elif band_ok and "no new continuous black band" not in verdict_l:
            errors.append(f"dark_stroke verdict (count rose, short runs) should say NO new continuous black band: {ds.get('verdict')}")
        if "regressed" in verdict_l:
            errors.append("dark_stroke verdict indicates regression vs v7 baseline")
        if ds.get("v5_pre_fix_baseline", {}).get("primary_dark_lt_010") != 8085:
            errors.append("dark_stroke v5 pre-fix baseline record missing")
        if "reintroduce the dark zigzag" not in ds.get("context", ""):
            errors.append("dark_stroke context (v7->v8 non-regression) missing")
        if "dark_run_max_px" not in ds.get("context", ""):
            errors.append("dark_stroke context does not document the longest-dark-run metric")
    # ---- Round-41 hairline/crown/parting scalp-coverage diagnostics (12 fixed ROIs)
    sc = metrics.get("scalp_coverage", {})
    if not isinstance(sc, dict) or "results" not in sc:
        errors.append("missing scalp_coverage diagnostics")
    else:
        for name in ("keys", "crown_keys", "hairline_keys", "lower_keys", "primary_keys"):
            if name not in sc:
                errors.append(f"scalp_coverage missing {name}")
        if sorted(sc.get("keys", [])) != sorted(SCALP_KEYS):
            errors.append(f"scalp_coverage keys mismatch: {sc.get('keys')}")
        if sorted(sc.get("crown_keys", [])) != sorted(SCALP_CROWN):
            errors.append(f"scalp_coverage crown_keys mismatch: {sc.get('crown_keys')}")
        if sorted(sc.get("hairline_keys", [])) != sorted(SCALP_HAIRLINE):
            errors.append(f"scalp_coverage hairline_keys mismatch: {sc.get('hairline_keys')}")
        if sorted(sc.get("lower_keys", [])) != sorted(SCALP_LOWER):
            errors.append(f"scalp_coverage lower_keys mismatch: {sc.get('lower_keys')}")
        if sc.get("primary_keys") != SCALP_PRIMARY:
            errors.append(f"scalp_coverage primary keys mismatch: {sc.get('primary_keys')}")
        if "TASK216_CONTEXT_PLACEHOLDER" in sc.get("task_216_context", "") or not sc.get("task_216_context"):
            errors.append("scalp_coverage task_216_context missing")
        sres = sc["results"]
        for key in SCALP_KEYS:
            if key not in sres:
                errors.append(f"scalp_coverage missing result for {key}")
                continue
            b, a = sres[key]["before_v7"], sres[key]["after_v8"]
            if b["pixels"] <= 0 or a["pixels"] <= 0:
                errors.append(f"scalp_coverage {key}: empty ROI")
            if sres[key]["roi"] != [SCALP_ROIS[key][0], SCALP_ROIS[key][1], SCALP_ROIS[key][2], SCALP_ROIS[key][3]]:
                errors.append(f"scalp_coverage {key}: ROI mismatch")
            if b["pink_bright"] <= 0:
                errors.append(f"scalp_coverage {key}: no bright-pink pixels in v7 baseline")
            if key in SCALP_HAIRLINE:
                # hairline-macro ROI bright-pink is essentially unchanged (forehead-dominated ROI);
                # allow a tiny non-material change but no material rise.
                if a["pink_bright"] > b["pink_bright"] * 1.02:
                    errors.append(f"scalp_coverage {key}: v8 bright-pink px materially higher than v7 ({b['pink_bright']}->{a['pink_bright']})")
            elif key in SCALP_PRIMARY and a["pink_bright"] >= b["pink_bright"]:
                errors.append(f"scalp_coverage {key}: v8 bright-pink px not lower than v7 ({b['pink_bright']}->{a['pink_bright']})")
            elif key not in SCALP_PRIMARY and a["pink_bright"] > b["pink_bright"]:
                errors.append(f"scalp_coverage {key}: v8 bright-pink px higher than v7 ({b['pink_bright']}->{a['pink_bright']})")
            if a["mean_luma"] > b["mean_luma"] + 0.004:
                errors.append(f"scalp_coverage {key}: v8 mean luma increased ({b['mean_luma']}->{a['mean_luma']})")
        for label, tkey in (("crown", "crown_totals"), ("hairline", "hairline_totals"), ("lower", "lower_totals")):
            t = sc.get(tkey, {})
            tb, ta = t.get("before_v7", {}), t.get("after_v8", {})
            if tb.get("pink_bright", 0) <= 0:
                errors.append(f"scalp_coverage {label} baseline bright-pink missing")
            if label == "hairline":
                if ta.get("pink_bright", 0) > tb.get("pink_bright", 0) * 1.02:
                    errors.append(f"scalp_coverage hairline: v8 bright-pink px materially higher than v7 ({tb.get('pink_bright')}->{ta.get('pink_bright')})")
            elif ta.get("pink_bright", 10**9) >= tb.get("pink_bright", 0):
                errors.append(f"scalp_coverage {label}: v8 bright-pink px not lower than v7 ({tb.get('pink_bright')}->{ta.get('pink_bright')})")
            if ta.get("mean_luma", 9.0) > tb.get("mean_luma", 0.0) + 0.004:
                errors.append(f"scalp_coverage {label}: mean luma increased ({tb.get('mean_luma')}->{ta.get('mean_luma')})")
        ct = sc.get("crown_totals", {})
        red = (ct.get("reduction_pct", {}) or {}).get("pink_bright", 0.0) or 0.0
        if ct.get("after_v8", {}).get("pink_bright_pct", 100.0) >= ct.get("before_v7", {}).get("pink_bright_pct", 0.0):
            errors.append("scalp_coverage crown bright-pink pct did not drop")
        ht = sc.get("hairline_totals", {})
        hred = (ht.get("reduction_pct", {}) or {}).get("pink_bright", 0.0) or 0.0
        if hred < -2.0:
            errors.append(f"scalp_coverage hairline bright-pink increased ({hred:.1f}%)")
        if hred < 10.0 and "did NOT materially drop" not in sc.get("verdict", ""):
            errors.append(f"scalp_coverage verdict must state hairline pink did NOT materially drop when reduction is {hred:.1f}%: {sc.get('verdict','')[:120]}")
        lt = sc.get("lower_totals", {})
        lred = (lt.get("reduction_pct", {}) or {}).get("pink_bright", 0.0) or 0.0
        if lred < 15.0:
            errors.append(f"scalp_coverage front-hairline/lower-part bright-pink reduction {lred:.1f}% below >=15% guard")
        for k, lim in (("chignon-macro-part", 45.0), ("braid-macro-part", 44.0)):
            apct = sres.get(k, {}).get("after_v8", {}).get("pink_bright_pct", 100.0)
            if apct > lim:
                errors.append(f"scalp_coverage {k}: v8 bright-pink {apct}% above task-216 target <=~{lim:.0f}%")
        if "hairline" not in sc.get("verdict", "") or "lower" not in sc.get("verdict", ""):
            errors.append(f"scalp_coverage verdict missing hairline/lower parts: {sc.get('verdict')}")
    pstats = [f["portrait_stats"] for f in frames]
    if sum(p["highlight_pixels"] for p in pstats) <= 0:
        errors.append("no highlights fed bloom on any frame")
    if max(p["bloom_added_max_8bit"] for p in pstats) > 255.0 * 0.41:
        errors.append("bloom added exceeds max_added bound")
    face = metrics.get("best_face_path", {})
    if "FemaleEyeSurface" not in face.get("generated_eyes", "") or not face.get("generated_eyes", "").startswith("active"):
        errors.append("generated eyes path not recorded active")
    if "atlas_for_parameters" not in face.get("complexion", ""):
        errors.append("best complexion path not recorded")
    skin = face.get("skin_microdetail", "")
    if "verified ACTIVE" not in skin or "filtered_microheight" not in skin or "parameters.r" not in skin:
        errors.append("skin microdetail verification note missing/weak")
    g = prov["git"]
    if g.get("status_filtered_external", 0) <= 0 or "anatomy" not in g.get("filtered_scope", ""):
        errors.append("missing anatomy/HDR filtered scope")
    if "non_hair_external_entries" not in g:
        errors.append("missing non_hair_external_entries")
    if any(("photoreal-anatomy" in line or "hotel_room" in line or "lythwood" in line) for line in g.get("status", [])):
        errors.append("anatomy/HDR entry leaked into status")
    if "NOT photorealistic" not in prov.get("status_callout", "") and "NOT photorealistic" not in metrics.get("status", ""):
        errors.append("missing honest status callout")
    total = tree_bytes(out)
    mib = total / 1048576
    if not (SIZE_BUDGET_MIB[0] <= mib <= SIZE_BUDGET_MIB[1]):
        errors.append(f"evidence size {mib:.2f} MiB outside {SIZE_BUDGET_MIB}")
    if summary.get("total_bytes") != total:
        errors.append("summary total_bytes stale")
    for p in (out / "README.md", out / "references/CREDITS.md", ROOT / "docs/hair-photorealism.md"):
        if not p.is_file():
            errors.append(f"missing doc {rel(p)}")
    for p in [out / "README.md", ROOT / "docs/hair-photorealism.md"]:
        if p.is_file() and "@@" in p.read_text():
            errors.append(f"unresolved placeholder in {rel(p)}")
    info = {
        "ok": not errors,
        "errors": errors,
        "frames": len(frames),
        "base_frames": len([f for f in frames if f["view"] not in EXTRA_VIEWS]),
        "macro_frames": len([f for f in frames if f["view"] in MACRO_VIEWS]),
        "crown_frames": len([f for f in frames if f["view"] == CROWN_MACRO_VIEW]),
        "hairline_frames": len([f for f in frames if f["view"] == HAIRLINE_MACRO_VIEW]),
        "presets": len(presets),
        "views": len(views),
        "ab_pairs": len(ab),
        "v7_frames": len([f for f in frames if "v7" in f]),
        "v7_diag_frames": len(V7_DIAG_KEYS),
        "v7_v8_pairs": len(v77),
        "dof_diag_images": len(list((out / "dof").glob("*.jpg"))) if (out / "dof").exists() else 0,
        "reference_boards": len(metrics["references"]),
        "dark_stroke_primary_before_lt010": (ds.get("primary_totals", {}).get("before_v7", {}) or {}).get("dark_lt_010") if isinstance(ds, dict) else None,
        "dark_stroke_primary_after_lt010": (ds.get("primary_totals", {}).get("after_v8", {}) or {}).get("dark_lt_010") if isinstance(ds, dict) else None,
        "dark_run_max_before": (ds.get("primary_totals", {}).get("before_v7", {}) or {}).get("dark_run_max_px") if isinstance(ds, dict) else None,
        "dark_run_max_after": (ds.get("primary_totals", {}).get("after_v8", {}) or {}).get("dark_run_max_px") if isinstance(ds, dict) else None,
        "scalp_crown_pink_bright_before": (sc.get("crown_totals", {}).get("before_v7", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_crown_pink_bright_after": (sc.get("crown_totals", {}).get("after_v8", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_crown_pink_reduction_pct": (sc.get("crown_totals", {}).get("reduction_pct", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_hairline_pink_bright_before": (sc.get("hairline_totals", {}).get("before_v7", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_hairline_pink_bright_after": (sc.get("hairline_totals", {}).get("after_v8", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_hairline_pink_reduction_pct": (sc.get("hairline_totals", {}).get("reduction_pct", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_lower_pink_reduction_pct": (sc.get("lower_totals", {}).get("reduction_pct", {}) or {}).get("pink_bright") if isinstance(sc, dict) else None,
        "scalp_crown_mean_luma_before": (sc.get("crown_totals", {}).get("before_v7", {}) or {}).get("mean_luma") if isinstance(sc, dict) else None,
        "scalp_crown_mean_luma_after": (sc.get("crown_totals", {}).get("after_v8", {}) or {}).get("mean_luma") if isinstance(sc, dict) else None,
        "total_bytes": total,
        "total_mib": round(mib, 2),
        "sources": len(prov["sources"]),
        "outputs": len(prov["outputs"]),
        "non_hair_external_entries": g.get("non_hair_external_entries"),
        "anatomy_hdr_filtered": g.get("status_filtered_external"),
        "determinism": det.get("frame"),
    }
    if verbose:
        print("LOOKDEV SELFCHECK:", "OK" if info["ok"] else "FAIL", json.dumps(info))
        for e in errors:
            print("  ERROR:", e)
    return info["ok"], errors, info


def write_readme(out: Path, metrics: dict, summary: dict, prov: dict) -> None:
    g = prov["git"]
    det = metrics.get("determinism") or {}
    agg = summary["aggregate"]
    post = metrics["post"]
    dof = post["dof_v8"]
    dof2 = post["dof_proof_v2_backdrop_layer"]
    face = metrics["best_face_path"]
    refs = metrics["references"]
    total = summary["total_bytes"]
    ds = metrics["dark_stroke"]
    dsr = ds["results"]
    dst = ds["primary_totals"]
    sc = metrics["scalp_coverage"]
    scr = sc["results"]
    sct = sc["crown_totals"]
    sht = sc["hairline_totals"]
    slt = sc["lower_totals"]
    spt = sc["primary_totals"]
    sat = sc["all_totals"]
    lines = []
    a = lines.append

    def src_hash(path: str) -> str:
        for src in prov["sources"]:
            if src["path"] == path:
                return src["sha256"][:8]
        return "?"

    ribbon_doc_hash = sha256(ROOT / "docs/hair-ribbons.md")[:8]
    ref_stats = [r["reference_whole_image_stats"] for r in refs]
    a("# Hair studio look-dev v8 — hairline macro views, extended scalp-coverage diagnostics, baby-hair evidence, honest rubric (task-217, round 41)")
    a("")
    a("> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**")
    a("> These images are an artist-directed hair-shader look-dev exercise, not a photoreal")
    a("> human-hair result; there is no photograph-reference validation, no perceptual score,")
    a("> and no claim of photorealism. Round 41 (v8) keeps the round-36 post chain **unchanged**")
    a("> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp), rebuilds on the")
    a("> frozen **task-216** sources (cluster-bias fix, denser seam/front stubble, baby-hair wisps,")
    a("> extended hairline shadow; the round-40 task-213 crown/scalp tint and round-39 task-210")
    a("> body-skin UV/iris-branch dark-zigzag fixes are retained; hair guide topology unchanged),")
    a("> adds **2 new `macro-hairline` views** (chignon, high-ponytail; head-included front")
    a("> hairline/temple close-up, 24°, ~0.35 m) and **extends `scalp_coverage` to 12 fixed")
    a("> ROIs** (2 crown macros + 2 hairline macros + 5 macro-part + chignon-crown + 2")
    a("> front-hairline/lower-part bands; bright-pink/skin px & %, mean luma, dark hair/stubble")
    a("> coverage, v7/ vs v8 decoded JPEGs). It also re-checks the dark-stroke fix")
    a("> (`dark_stroke`: v7→v8 non-regression; v7 is the post-fix baseline; the v5 pre-fix")
    a("> baseline is history). Round-38/39/40 source polish is unchanged from the corrected")
    a("> notes; the 4+4 reference boards are unchanged. Round-40 v7 evidence is kept in `v7/`;")
    a("> `v7-v8-sheet.jpg` is a **JPEG-domain source-change before/after, not a post A/B** (same")
    a("> quality settings). Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).")
    a("")
    a("## What is new in v8 (round 41)")
    a("")
    a("- **Hairline/parting fix (task-216, source-only)**: fixes the round-40 whorl cluster-size")
    a("  bias (now 2–3-stub clusters near the whorl), raises seam/front-hairline stubble and the")
    a("  total stub budget, adds **baby-hair wisps** (fine short curved hairs at the front")
    a("  hairline/temple) and extends the localised **scalp root shadow** to the lower front")
    a("  hairline/temple + lower front centre-part (away from the forehead/face). See")
    a("  `docs/hair-ribbons.md` Round-41 section for the exact source change and measurements.")
    a("  **Outcome (measured below): parting + lower-front bands bright-pink materially reduced**")
    a("  (chignon-macro-part −44.7%, braid-macro-part −29.7%; chignon-lower −38.3%,")
    a("  braid-lower −28.0%); **hairline-macro ROI bright-pink essentially unchanged** (2.4% lower;")
    a("  chignon flat, high-ponytail −4.3%; forehead-dominated ROI + localised/soft shadow, it did")
    a("  not materially drop); baby-hair wisps present but subtle; crown reduced-not-fixed; 0/8.")
    a("- **NEW `macro-hairline` views** (2 frames): `chignon-macro-hairline`,")
    a("  `high-ponytail-macro-hairline` — head-included front hairline/temple close-up, 24°,")
    a("  ~0.35 m; exposes the baby-hair wisps, front-hairline pink band, temples and hairline")
    a("  silhouette. New `hairline-contact-sheet.jpg` (2 presets × 1 view). `wolf-cut` was")
    a("  dropped to keep the evidence in the 38–39.5 MiB target (2 hairline presets).")
    a("- **Extended `scalp_coverage` diagnostics** in `metrics.json` / `summary.json`: 12 fixed")
    a("  ROIs at 1920x1080 — 2 crown macros, 2 hairline macros, 5 macro-part, chignon-crown,")
    a("  and 2 **front-hairline/lower-part** bands (lower bands of the chignon/braid macro-part")
    a("  ROIs). Classes on display-referred sRGB (0..1): **`pink_bright` (PRIMARY,")
    a("  bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88;")
    a("  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm (R−B≥0.06, R≥G) & sat≤0.45;")
    a("  `dark_hair` = luma<0.28 (dark hair/stubble/baby-hair coverage); `hair_stubble_cover_pct`")
    a("  = 100−pink_bright_pct (non-bright-pink rest; coverage proxy, NOT real follicle coverage).")
    a("  before = decoded round-40 v7 JPEG in `v7/`, after = decoded round-41 v8 JPEG in")
    a("  `frames/` (both JPEG-decoded, same decoder).")
    a("- **v7 before-frames in `v7/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + **2")
    a("  hairline-macro before-frames**. There was no macro-hairline view in v7, so the 2 hairline")
    a("  before-frames were captured with the **round-40 v7 sources + the new macro-hairline")
    a("  camera** (camera-only addition; same post/lighting; v7 frozen hashes verified at capture).")
    a("  `v7-v8-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).")
    a("- **Counts: 69 frames** = 50 base + 15 macro (5×3) + 2 crown macro + 2 hairline macro.")
    a("- **Dark stroke still gone / non-regression**: v7→v8 primary-ROI dark<0.10 px")
    a(f"  {dst['before_v7']['dark_lt_010']}→{dst['after_v8']['dark_lt_010']} ({dst['reduction_pct']['dark_lt_010']:+.1f}% vs v7; v7 is the")
    a("  post-task-213 fixed baseline, far below the v5 pre-fix 8,085). The body-skin UV/atlas +")
    a("  eye-branch fix is retained; round-41's stubble/baby-hair/shadow change does not")
    a("  reintroduce the zigzag (longest continuous dark run")
    a(f"  {dst['before_v7'].get('dark_run_max_px','n/a')}→{dst['after_v8'].get('dark_run_max_px','n/a')} px).")
    a("- **Round-38/39/40 source polish unchanged from the corrected notes** (modest effects;")
    a("  verifier38 measurements): soft tip alpha **works** but recedes visible ends (hair-mask")
    a("  coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame")
    a("  height); 6-sub-fibre braid **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px >8; still twisted")
    a("  ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49% px >8; long straight")
    a("  criss-cross strips remain essentially unchanged; displacement can reach ~1.38× amplitude);")
    a("  the round-38 dark-stroke mitigation attempt was not visibly reduced — the shipped")
    a("  v4→v5 frames do not show the claimed reduction and the dark core was at least as dark/wide as v4 (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38)")
    a("  — superseded by the task-210 root-cause fix. **Round-37 stubble v2 baseline** before")
    a("  task-213: 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter ±0.55 mm/axis")
    a("  primary (≈±0.78 mm radial) / ±2.25 mm/axis mates (≈±3.18 mm radial); crown/whorl +2.8")
    a("  smooth falloff 20–75 mm (≈0.84 at 55 mm); hairline +1.0; 2,157 scalp triangles /")
    a("  0.03258 m². Task-213 raised crown/whorl priority (two-scale +4.6/+2.0), STUB_TARGET")
    a("  5,600→7,000, seam 3.4→1.4 + root-shadow tint; task-216 fixes the cluster bias, denser")
    a("  seam/front stubble, baby-hair wisps and extended hairline shadow as above.")
    a("- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x")
    a("  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),")
    a("  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,")
    a("  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.")
    a("  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred")
    a("  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) blur only")
    a("  the empty clear-colour gradient (no real backdrop); `macro-part`, `macro-crown`,")
    a("  `macro-hairline` and base head/backdrop views have a real backdrop. `macro-part`")
    a("  non-hair subject blur is 0–149 px (head/scalp essentially sharp); `macro-crown` is")
    a("  head-included (far head rim/torso defocused); **`macro-hairline` is head-included")
    a("  front hairline/temple: real backdrop defocused (1.1–1.3 M px), face/forehead in focus")
    a("  (non-hair subject blur 0 px)**.")
    a("- **No new post parameters, no new lights/material controls, no fake detail**: no")
    a("  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;")
    a("  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–40.")
    a("")
    a("## Crown/parting/hairline scalp-coverage diagnostics (objective, v7 → v8)")
    a("")
    a("ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail")
    a("(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail")
    a("(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),")
    a("soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);")
    a("front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower")
    a("(520,960,900,1030). Crown-macro ROIs are inside the hair/scalp; hairline ROIs are the")
    a("front hairline + temples + upper forehead band; `before` = decoded v7 JPEG in `v7/`,")
    a("`after` = decoded v8 JPEG in `frames/` (both JPEG domain; no mixed raw/JPEG).")
    a("")
    a(f"**Task-216 context**: {sc.get('task_216_context', '')}")
    a("")
    a("| key | group | ROI px | bright-pink px v7→v8 | bright-pink % v7→v8 | broad bright-skin % v7→v8 | mean luma v7→v8 | dark hair/stubble % v7→v8 | cover % v7→v8 | bright-pink red. |")
    a("|---|---|---|---|---|---|---|---|---|---|")
    for key in SCALP_KEYS:
        r = scr.get(key)
        if not r:
            continue
        b, af, rp = r["before_v7"], r["after_v8"], r["reduction_pct"]
        red = rp["pink_bright"]
        reds = "n/a" if red is None else f"{red:.1f}%"
        a(f"| {key} | {r['group']} | {b['pixels']} | {b['pink_bright']}→{af['pink_bright']} | {b['pink_bright_pct']}→{af['pink_bright_pct']} | {b['skin_bright_pct']}→{af['skin_bright_pct']} | {b['mean_luma']}→{af['mean_luma']} | {b['dark_hair_pct']}→{af['dark_hair_pct']} | {b['hair_stubble_cover_pct']}→{af['hair_stubble_cover_pct']} | {reds} |")
    a("")
    for label, t in (("Crown-macro (2 keys)", sct), ("Hairline macros (2 keys, new)", sht), ("Front-hairline/lower-part bands (2 keys, new)", slt), ("Primary (9 keys)", spt), ("All 12 ROIs", sat)):
        b, af, rp = t["before_v7"], t["after_v8"], t["reduction_pct"]
        a(f"**{label}**: bright-pink px {b['pink_bright']}→{af['pink_bright']} ({rp['pink_bright']:+.1f}% reduction); bright-pink {b['pink_bright_pct']}%→{af['pink_bright_pct']}%; broad bright-skin {b['skin_bright_pct']}%→{af['skin_bright_pct']}% ({rp['skin_bright']:+.1f}%); mean luma {b['mean_luma']}→{af['mean_luma']} ({rp['mean_luma']:+.1f}%); dark hair/stubble {b['dark_hair_pct']}%→{af['dark_hair_pct']}%; cover {b['hair_stubble_cover_pct']}%→{af['hair_stubble_cover_pct']}%.")
        a("")
    a(f"**Measured verdict (v7→v8)**: {sc['verdict']}.")
    a("")
    a("These are objective pixel-class counts in fixed ROIs, not a perceptual score. The")
    a("bright-pink class is a **coverage proxy** (red/pink chroma + luma mask tuned to separate")
    a("bright scalp from neutral/brown hair highlights), not a skin segmentation; the broad")
    a("`skin_bright` sensitivity class also catches bright hair highlights. **Hairline macros:")
    a("bright-pink essentially unchanged** (306,131→298,879, −2.4%: chignon flat +0.05%,")
    a("high-ponytail −4.3%) — the hairline ROI is forehead-dominated and the extended hairline")
    a("shadow is localised/soft (it does not darken the forehead); dark hair/stubble")
    a("22.8%→23.1% (baby-hair wisps present but subtle). **Front-hairline/lower-part bands**")
    a("(lower bands of the chignon/braid macro-part ROIs) dropped materially: chignon-lower")
    a("60.5%→37.3% (−38.3%), braid-lower 58.2%→41.9% (−28.0%). **Parting** chignon-macro-part")
    a("56.65%→31.31% (−44.7%), braid-macro-part 51.85%→36.47% (−29.7%), chignon-crown")
    a("54.69%→38.68% (−29.3%); **crown** 14,416→4,098 (−71.6%). **The lower front hairline")
    a("still reads pinkish**; baby-hair wisps are sparse; the hairline silhouette is still fairly")
    a("circular. **Crown**")
    a("patch stays reduced-not-fixed; **parting** bands: chignon/braid macro-part v8 bright-pink")
    cp = scr.get("chignon-macro-part"); bp = scr.get("braid-macro-part")
    if cp and bp:
        a(f"is {cp['after_v8']['pink_bright_pct']}% / {bp['after_v8']['pink_bright_pct']}% (v7 {cp['before_v7']['pink_bright_pct']}% / {bp['before_v7']['pink_bright_pct']}%), residual pink at the lower front hairline.")
    else:
        a("is in the table above; residual pink at the lower front hairline.")
    a("")
    a("## Dark-stroke stability diagnostics (v7 → v8; the fix is retained)")
    a("")
    a("Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin")
    a("shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus")
    a("`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band")
    a("persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex guard +")
    a("clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in")
    a("`hair_ribbons/density.rs`; old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,")
    a("new floor 1−20/128 = **0.84375**) brought the decoded-JPEG primary-ROI dark<0.10 count")
    a("8,085→968 (−88.0%, round 39); round 40 kept it at 968→1,035 (v6→v7, +6.9%, longest run")
    a("5→7 px); round 41 keeps it gone: `before` = v7 (post-fix baseline), `after` = v8.")
    a("")
    a(f"Primary ROI totals: <0.10 **{dst['before_v7']['dark_lt_010']}→{dst['after_v8']['dark_lt_010']}** ({dst['reduction_pct']['dark_lt_010']:+.1f}% vs v7), <0.12 {dst['before_v7']['dark_lt_012']}→{dst['after_v8']['dark_lt_012']}, <0.20 {dst['before_v7']['dark_lt_020']}→{dst['after_v8']['dark_lt_020']}, mean luma {dst['before_v7']['mean_luma']}→{dst['after_v8']['mean_luma']}; longest continuous dark run {dst['before_v7'].get('dark_run_max_px','n/a')}→{dst['after_v8'].get('dark_run_max_px','n/a')} px.")
    a("")
    a("| key | primary | <0.10 v7→v8 | <0.12 v7→v8 | <0.20 v7→v8 | mean luma v7→v8 | longest continuous dark run px |")
    a("|---|---|---|---|---|---|---|")
    for key in STROKE_KEYS:
        r = dsr.get(key)
        if not r:
            continue
        b, af = r["before_v7"], r["after_v8"]
        a(f"| {key} | {'yes' if r['primary'] else 'no'} | {b['dark_lt_010']}→{af['dark_lt_010']} | {b['dark_lt_012']}→{af['dark_lt_012']} | {b['dark_lt_020']}→{af['dark_lt_020']} | {b['mean_luma']}→{af['mean_luma']} | {b.get('dark_run_max_px','n/a')}→{af.get('dark_run_max_px','n/a')} |")
    a("")
    a(f"**Measured verdict (v7→v8)**: {ds['verdict']}.")
    a("")
    a("A continuous black band/rope would produce long dark runs; short runs mean the remaining")
    a("dark<0.10 px are stubble dashes / baby-hair/rootlet pixels. Counts can rise slightly when")
    a("stubble gets denser; the **no new black band** check is the run length, not only the")
    a("count. The dark zigzag remains gone; no −100% claim.")
    a("")
    a("## Hairline macro views (`macro-hairline`, new in round 41)")
    a("")
    a("`chignon-macro-hairline` and `high-ponytail-macro-hairline`: head-included front")
    a("hairline/temple close-up at 24°, camera ~0.35 m, framed on the front hairline/upper-")
    a("forehead/temple box (camera front, slightly above-right); `hairline-contact-sheet.jpg`")
    a("shows both. They expose the front hairline, temples, upper forehead and hairline")
    a("silhouette at close range: **baby-hair wisps are present** as fine short curved dark")
    a("hairs along the hairline/temple (task-216) but remain subtle/sparse and read as short")
    a("dashes/wisps rather than a full feathered baby-hair fringe. **Hairline-macro bright-pink")
    a("is essentially unchanged (2.4% lower)** — the ROI is forehead-dominated and the extended")
    a("hairline shadow is localised/soft (does not darken the forehead); the material pink drops")
    a("are in the **lower-front bands** (chignon-lower −38.3%, braid-lower −28.0%) and the")
    a("**parting** (chignon-macro-part −44.7%, braid-macro-part −29.7%) measured on the")
    a("macro-part ROIs, above. The lower front hairline is **still pinkish**; the hairline")
    a("outline is still fairly circular; the temples and forehead remain smooth mannequin skin.")
    a("A `wolf-cut` hairline view was considered and dropped (2 presets chosen) to keep the")
    a("evidence at 38–39.5 MiB.")
    a("")
    a("## What is here")
    a("")
    a(f"- `frames/<preset>-<view>.jpg` — **{summary['frames']} v8 frames** (50 base + 15 macro +")
    a("  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91")
    a("  (macro/crown/hairline q83).")
    a("- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro")
    a("  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;")
    a("  **`hairline-contact-sheet.jpg`** — 2 hairline presets x `macro-hairline`.")
    a("- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;")
    a("  `ab-sheet.jpg` = flat vs v8 pairs (back, closeup).")
    a("- `v7/<preset>-<view>.jpg` — 20 round-40 v7 flat frames (task-213 sources, q91) plus 8")
    a("  v7 scalp/dark-stroke diagnostic frames (sleek-long-macro-crown,")
    a("  bubble-ponytail-macro-crown, chignon-macro-part, braid-macro-part, chignon-crown,")
    a("  soft-waves-macro-part, wolf-cut-macro-part, curly-macro-part) plus **2 hairline-macro")
    a("  before-frames** (chignon-macro-hairline, high-ponytail-macro-hairline; round-40 v7")
    a("  sources + the new macro-hairline camera); `v7-v8-sheet.jpg` = round-40 v7 vs round-41")
    a("  v8 pairs (JPEG-domain source-change; same q91/q83; post unchanged).")
    a(f"- `dof/{{depth,coc}}-<key>.jpg` — 5 keys / 10 maps: " + ", ".join(DOF_KEYS) + " (the")
    a("  earlier braid-closeup / braid-macro-braid / soft-waves-macro-end maps were retired to")
    a("  make budget room for the 2 hairline macros).")
    a("- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**")
    a("  close-up boards; v8 render left, licensed Pexels photo right, credit captions +")
    a("  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.")
    a("- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v8 A/B, v7→v8")
    a("  source-change, `dark_stroke` (v7→v8 non-regression), `scalp_coverage` (12 ROIs,")
    a("  v7→v8 hairline/crown/parting/lower-part), macro/crown/hairline aggregates, DOF proof,")
    a("  bloom/halation, determinism, post params, face path + skin verification, reference")
    a("  records. `summary.json`, `provenance.json`, `README.md`, `logs/`.")
    a("")
    a("## Presets and views / reference mapping")
    a("")
    a("Presets: " + ", ".join(f"`{p}`" for p in summary["presets"]) + ".")
    a("")
    a("Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`")
    a("(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),")
    a("`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,")
    a("wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip")
    a("cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).")
    a("Crown macro: `macro-crown` (head-included top view of crown/whorl) for `sleek-long`")
    a("and `bubble-ponytail`. Hairline macro: `macro-hairline` (head-included front")
    a("hairline/temple close-up) for `chignon` and `high-ponytail`. Macro/crown/hairline")
    a("cameras 0.27–0.72 m (hairline 0.35 m) at 24 deg; macro-part/crown/hairline")
    a("head-included, macro-braid/end hair-only.")
    a("")
    a("Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,")
    a("curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,")
    a("chignon-macro-part, soft-waves-macro-end.")
    a("")
    a("## A/B and before/after results (descriptive, not perceptual scores)")
    a("")
    a(f"- **flat → v8** over the 20 flat pairs: mean hair-mask luma shift **{agg['ab_mean_luma_delta_pct']:+.2f}%**,")
    a(f"  edge ratio **{agg['ab_edge_energy_ratio']:.3f}**, HF ratio **{agg['ab_hf_energy_ratio']:.3f}** (grain + bloom + tone;")
    a("  no sharpening or added structure; ranges 1.035–1.136 / 1.038–1.143).")
    if agg.get("v7_v8_hair_mean_luma_delta_pct") is not None:
        a("- **v7 → v8** (round-40 v7 JPEG evidence on task-213 sources vs round-41 v8 on task-216")
        a("  sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):")
        a(f"  hair mean-luma change **{agg['v7_v8_hair_mean_luma_delta_pct']:+.2f}%**, hair edge ratio **{agg['v7_v8_hair_edge_energy_ratio']:.3f}**, HF ratio")
        a(f"  **{agg['v7_v8_hair_hf_energy_ratio']:.3f}**, hair mean abs diff {agg['v7_v8_hair_mean_abs_diff_8bit']:.2f}/255 (range")
        a(f"  {agg['v7_v8_hair_mean_abs_diff_8bit_range'][0]:.2f}–{agg['v7_v8_hair_mean_abs_diff_8bit_range'][1]:.2f}); background mean abs diff")
        a(f"  {agg['v7_v8_background_mean_abs_diff_8bit']:.2f}/255, background edge ratio {agg['v7_v8_background_edge_energy_ratio']:.3f}, HF ratio")
        a(f"  {agg['v7_v8_background_hf_energy_ratio']:.3f}. Deltas include the task-216 cluster-bias fix + denser")
        a("  seam/front stubble + baby-hair wisps + extended hairline shadow; they are not")
        a("  evidence that v8 post is better. Background caveat: the v7 defocused backdrop edge")
        a("  energy is only ~0.0003, so the background edge ratio is noisy (per-view up to ~3× on")
        a("  back views); absolute background edge energy stays tiny vs hair 0.03–0.07 and")
        a("  background mean abs diff is only ~0.5/255 — no backdrop change, descriptive only.")
    else:
        a("- **v7 → v8**: no v7 before-frames present in this partial/debug run.")
    a(f"- **DOF integrity**: {agg['dof_frames_with_depth']}/69 frames report 0 hair pixels blurred; {agg['dof_pixels_blurred_mean']:.0f}")
    a(f"  pixels/frame blurred on average; {agg['dof_non_hair_subject_pixels_blurred_total']} far/near non-hair subject pixels;")
    a(f"  crown non-hair subject pixels blurred total {agg['crown_non_hair_subject_pixels_blurred_total']}; macro-part")
    a(f"  non-hair subject blur range {agg['macro_part_non_hair_subject_pixels_blurred_range']} px; v2 backdrop-layer proof (round 35):")
    a(f"  HF ratio {dof2['hf_energy_ratio']:.3f}, edge {dof2['edge_energy_ratio']:.3f}.")
    a("")
    a("Hair-mask diagnostics over the 69 v8 frames (Rec.709, 0..1):")
    a("")
    a(f"- mean luma {min(f['studio']['mean_luma'] for f in metrics['frames']):.3f}–{max(f['studio']['mean_luma'] for f in metrics['frames']):.3f} (aggregate {agg['studio_mean_luma']:.3f})")
    a(f"- edge energy {min(f['studio']['edge_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['edge_energy'] for f in metrics['frames']):.4f} (aggregate {agg['studio_edge_energy']:.4f})")
    a(f"- high-frequency energy {min(f['studio']['hf_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['hf_energy'] for f in metrics['frames']):.4f} (aggregate {agg['studio_hf_energy']:.4f})")
    a(f"- 8x8 local contrast {min(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}–{max(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f} (aggregate {agg['studio_local_contrast_8x8']:.4f})")
    a(f"- macro+crown+hairline frames (19): hair pixels mean {agg['macro_hair_pixels_mean']:.0f}; mean luma {agg['macro_studio_mean_luma']:.3f}; edge {agg['macro_studio_edge_energy']:.4f}; HF {agg['macro_studio_hf_energy']:.4f}")
    a(f"- crown macro (2): hair pixels mean {agg['crown_hair_pixels_mean']:.0f}; mean luma {agg['crown_studio_mean_luma']:.3f}; edge {agg['crown_studio_edge_energy']:.4f}")
    a("")
    if ref_stats:
        a("Reference whole-image statistics (face/background/model included, NOT directly comparable")
        a(f"to hair-mask render stats): mean luma {min(s['mean_luma'] for s in ref_stats):.3f}–{max(s['mean_luma'] for s in ref_stats):.3f}; edge energy")
        a(f"{min(s['edge_energy'] for s in ref_stats):.4f}–{max(s['edge_energy'] for s in ref_stats):.4f}; high-frequency energy {min(s['hf_energy'] for s in ref_stats):.4f}–{max(s['hf_energy'] for s in ref_stats):.4f};")
        a(f"8x8 local contrast {min(s['local_contrast_8x8'] for s in ref_stats):.4f}–{max(s['local_contrast_8x8'] for s in ref_stats):.4f}. Reference photographs are much softer")
        a("than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.")
    else:
        a("Reference statistics: no reference boards present in this partial/debug run.")
    a("")
    a("## Reference boards — licensed photographs, NOT calibrated matches")
    a("")
    a("| board | kind | render frame | reference | author | source |")
    a("|---|---|---|---|---|---|")
    for r in refs:
        a(f"| {r['style']} | {r['kind']} | `{r['render_key']}` | `{r['reference_file'].split('/')[-1]}` | {r['author']} | {r['source_url']} |")
    a("")
    a("All 8 photos are Pexels License (credited; see `references/CREDITS.md` for titles, EXIF")
    a("notes and per-board mismatch notes). Every board is **not calibrated:** different")
    a("person, hair type, lighting, lens, depth of field and post; no similarity/perceptual")
    a("score. The macro pairs are closer in framing but still qualitative prompts; the")
    a("`macro-part` reference is a braiding-at-the-roots photo (hands), `macro-curly` is a")
    a("face-included portrait; mismatch notes say so on the boards.")
    a("")
    a("## Best available face path + skin microdetail verification")
    a("")
    a(f"- Generated eyes: {face['generated_eyes']}")
    a(f"- Complexion: {face['complexion']}")
    a(f"- Brows/lashes: {face['brows_lashes']}")
    a(f"- Skin: {face['skin']}")
    a(f"- **Skin microdetail verification**: {face['skin_microdetail']}")
    a("")
    a("## Determinism")
    a("")
    a(f"First frame `{det.get('frame')}` re-rendered at the end of the same process (generated eyes +")
    a(f"1x depth pass active): flat identical = **{det.get('flat_bytes_identical')}**, v8 studio identical =")
    a(f"**{det.get('studio_bytes_identical')}** (after one warm-up pass). Deterministic post (fixed hash")
    a("grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset")
    a("(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and")
    a("compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.")
    a("")
    a("## Reproduce / verify")
    a("")
    a("```sh")
    a("cargo build --release -p voxy_app --example hair_lookdev")
    a("target/release/examples/hair_lookdev --self-test")
    a("python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)")
    a("python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits")
    a("python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests")
    a("```")
    a("")
    a("## Provenance and scope")
    a("")
    a(f"- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes {len(prov['sources'])} lookdev/ribbon/BSDF/face/stubble")
    a(f"  sources, {len(prov['inputs'])} preset inputs, {len(prov['references'])} reference/credits inputs and {len(prov['outputs'])} outputs;")
    a("  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.")
    a(f"- **Filtering scope:** only anatomy/HDR WIP paths are filtered ({g['status_filtered_external']} entries; 0 anatomy/HDR")
    a(f"  remain in status). **{g['non_hair_external_entries']} non-hair external working-tree entries** remain in the")
    a("  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —")
    a("  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The")
    a("  whole-tree snapshot is captured at finalize time and may go stale after concurrent")
    a("  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.")
    a(f"  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the")
    a("  current tree as external non-hair files change.")
    a("- Round-41 lookdev was built on the FROZEN task-216 sources (see provenance for hashes:")
    a(f"  hair_scalp.rs {src_hash('crates/voxy_demos/src/hair_scalp.rs')}…, hair_ribbons.rs {src_hash('crates/voxy_demos/src/hair_ribbons.rs')}…, hair_ribbons/density.rs {src_hash('crates/voxy_demos/src/hair_ribbons/density.rs')}…,")
    a(f"  hair_ribbons.wgsl {src_hash('crates/voxy_demos/src/hair_ribbons.wgsl')}…, female_material.wgsl {src_hash('crates/voxy_demos/src/female_material.wgsl')}…, hair_generator.rs {src_hash('crates/voxy_demos/src/hair_generator.rs')}…,")
    a(f"  docs/hair-ribbons.md {ribbon_doc_hash}… — includes the round-36/37/38/39/40/41 lookdev addenda).")
    a("  The full 46-preset gallery rebuild is task-216's own evidence; this directory is the")
    a("  selected studio look-dev refresh. task-216 gallery minima/floors are recorded in")
    a("  `docs/hair-ribbons.md` and lookdev provenance.")
    a(f"- Evidence size: **{summary['total_mib']} MiB** ({total:,} bytes; budget")
    a(f"  {SIZE_BUDGET_MIB[0]:.0f}–{SIZE_BUDGET_MIB[1]:.0f} MiB, task-217 target <= ~40 MiB, prefer 38–39.5).")
    a("- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference")
    a("  boards q91, DOF diagnostics q90); round-40 `v7/` evidence is q91 base/q83 macro, so the")
    a("  v7→v8 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.")
    a("")
    a("## Known limitations / gaps")
    a("")
    a("- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion")
    a("  status, observed defects and what would be required. Round-41 hairline/stubble changes")
    a("  cannot make the geometry, optics or head photographic.")
    a("- **Hairline/parting: lower-front and parting pink materially reduced, but NOT fixed.**")
    a("  Hairline-macro bright-pink is **essentially unchanged** (2.4% lower; forehead-dominated")
    a("  ROI, localised/soft shadow that does not darken the forehead); the material drops are")
    a("  the lower-front bands (chignon-lower −38.3%, braid-lower −28.0%) and parting")
    a("  (chignon-macro-part −44.7%, braid-macro-part −29.7%). The lower front hairline still")
    a("  shows pink; baby hairs are short fine dashes/wisps (subtle), not a feathered fringe;")
    a("  hairline silhouette still fairly circular; forehead/temple remain smooth mannequin")
    a("  skin. **Crown patch: reduced, not fixed** (71.6% vs v7).")
    a("- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,")
    a("  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,")
    a("  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not")
    a("  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far")
    a("  background/far subject/near foreground defocused. Hair-only macros blur only the")
    a("  clear-colour gradient; macro-part head/scalp essentially sharp (0–149 px); crown macro")
    a("  is head-included (far head rim/torso defocused); hairline macro is head-included front")
    a("  hairline/temple: backdrop defocused, face/forehead in focus (0 px subject blur).")
    a("- Bloom/halation are image-space approximations of light scatter, not measured lens")
    a("  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material")
    a("  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–40.")
    a("- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble")
    a("  dashes, baby-hair wisps, strand striping, pale tips, fringe roots, the still-visible")
    a("  pink band of scalp with dashes over it, remaining crown patches (`macro-crown`),")
    a("  front-hairline/temple pink (`macro-hairline`), and mannequin skin. The")
    a("  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch")
    a("  artifact, not hair — is fixed by task-210 (v7→v8 non-regression above); a faint tonal")
    a("  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the")
    a("  tucked bun; `macro-braid` is a")
    a(f"  24 deg close lens ({agg['macro_camera_distance_m_range'][0]}–{agg['macro_camera_distance_m_range'][1]} m), not a true 1:1 macro.")
    a("  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.")
    a("- Generated eyes/complexion path is active; pore/microheight/roughness data reaches")
    a("  the body shader (verified), but the head/skin still read as a synthetic mannequin.")
    a("")
    (out / "README.md").write_text("\n".join(lines).rstrip() + "\n")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out-dir", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--references-dir", type=Path, default=None,
                    help="dir with reference JPEGs (default: <out-dir>/references)")
    ap.add_argument("--refresh-only", action="store_true", help="skip rendering; rehash sources/outputs and rewrite README/summary")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--width", type=int, default=None)
    ap.add_argument("--height", type=int, default=None)
    ap.add_argument("--jpeg-quality", type=int, default=None)
    ap.add_argument("--only", default=None, help="comma-separated presets (debug runs; not full evidence)")
    args = ap.parse_args()
    out = args.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    refs_dir = (args.references_dir or (out / "references")).resolve()
    if not args.refresh_only:
        if not (refs_dir / "CREDITS.md").exists():
            print(f"WARN: {refs_dir}/CREDITS.md missing", file=sys.stderr)
        with tempfile.TemporaryDirectory(prefix="voxy-lookdev-refs-") as tmp:
            png_dir = Path(tmp) / "png"
            n = convert_references(refs_dir, png_dir)
            print(f"converted {n} reference JPEGs -> PNG via sips", flush=True)
            extra = []
            if args.only:
                extra += ["--only", args.only]
            if args.width:
                extra += ["--width", str(args.width)]
            if args.height:
                extra += ["--height", str(args.height)]
            if args.jpeg_quality:
                extra += ["--jpeg-quality", str(args.jpeg_quality)]
            run_example(out, png_dir, extra, build=not args.no_build)
    metrics = read_metrics(out)
    # README/summary/provenance cross-reference each other's byte sizes and
    # hashes; iterate the cheap write/hash pass until the tree size converges
    # (previously a one-byte README edit left summary.total_bytes stale).
    prov = json.loads((out / "provenance.json").read_text())
    for _ in range(4):
        summary = write_summary(out, metrics, prov)
        write_readme(out, metrics, summary, prov)
        prov = update_provenance(out, refresh_only=args.refresh_only)
    ok, errors, info = selfcheck(out, verbose=True)
    print(f"evidence={rel(out)} size={info['total_mib']} MiB frames={info['frames']} outputs={info['outputs']} non_hair_external={info['non_hair_external_entries']}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
