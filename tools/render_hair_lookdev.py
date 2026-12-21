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
FLAT_VIEWS = ["back", "closeup"]
BODY_VIEWS = {"side", "crown", "closeup", "macro-part"}
HAIR_ONLY_VIEWS = {"back", "detail", "macro-braid", "macro-end"}
DOF_KEYS = ["braid-closeup", "chignon-crown",
            "braid-macro-braid", "soft-waves-macro-end", "chignon-macro-part", "wolf-cut-macro-part"]
ALL_VIEWS = VIEWS + MACRO_VIEWS
REFERENCES = [
    ("braid", "braid-kelvin-garba-31473242.jpg", "Kelvin Garba", "Pexels 31473242"),
    ("soft-waves", "waves-alexander-mass-31052908.jpg", "Alexander Mass", "Pexels 31052908"),
    ("curly", "curly-pietro-henricky-34244334.jpg", "Pietro Henricky", "Pexels 34244334"),
    ("chignon", "updo-abubakar-mamman-38552575.jpg", "abubakar mamman", "Pexels 38552575"),
    # round-38 macro reference boards (licensed Pexels close-ups)
    ("macro-braid", "braid-burak-evlivan-29858713.jpg", "Burak Evlivan", "Pexels 29858713"),
    ("macro-curly", "curls-eric-quinones-35721587.jpg", "Eric QUINONES", "Pexels 35721587"),
    ("macro-part", "part-vurzie-kim-15576674.jpg", "Vurzie Kim", "Pexels 15576674"),
    ("macro-end", "waves-rdne-stock-project-6923472.jpg", "RDNE Stock project", "Pexels 6923472"),
]
BASE_REFERENCE_STYLES = ["braid", "soft-waves", "curly", "chignon"]
MACRO_REFERENCE_STYLES = ["macro-braid", "macro-curly", "macro-part", "macro-end"]
MACRO_REFERENCE_KEYS = ["braid-macro-braid", "curly-macro-braid", "chignon-macro-part", "soft-waves-macro-end"]
SIZE_BUDGET_MIB = (36.0, 40.0)
TOP = "docs/engine-status-2026-12-12/hair/lookdev"


def preset_views(preset: str) -> list[str]:
    """Base 5 views for every preset plus 3 macro views for the macro subset."""
    return VIEWS + (MACRO_VIEWS if preset in MACRO_PRESETS else [])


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
    macro = [f for f in frames if f["view"] in MACRO_VIEWS]
    base = [f for f in frames if f["view"] not in MACRO_VIEWS]
    studio = [f["studio"] for f in frames]
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    v45 = [f["v5_vs_v4"] for f in frames if "v5_vs_v4" in f]
    v4frames = [f["v4"] for f in frames if "v4" in f]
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
            "macro_frames": sum(1 for r in rows if r["view"] in MACRO_VIEWS),
            "hair_pixels_mean": round(average([r["hair_pixels"] for r in rows])),
            "studio_mean_luma": round(average([r["studio"]["mean_luma"] for r in rows]), 4),
            "studio_edge_energy": round(average([r["studio"]["edge_energy"] for r in rows]), 5),
            "studio_hf_energy": round(average([r["studio"]["hf_energy"] for r in rows]), 5),
            "studio_local_contrast_8x8": round(average([r["studio"]["local_contrast_8x8"] for r in rows]), 5),
        }
    total = tree_bytes(out)
    summary = {
        "schema": "voxy.hair.lookdev.summary.v5",
        "generated_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "status": "stylised studio look-dev on a synthetic mannequin - NOT photorealistic",
        "resolution": metrics["resolution"],
        "msaa": metrics["msaa"],
        "presets": metrics["presets"],
        "views": metrics["views"],
        "macro_views": metrics["macro_views"],
        "macro_presets": metrics["macro_presets"],
        "flat_views": metrics["flat_views"],
        "hair_only_views": sorted(HAIR_ONLY_VIEWS),
        "body_included_views": sorted(BODY_VIEWS),
        "frames": len(frames),
        "base_frames": len(base),
        "macro_frames": len(macro),
        "ab_flat_pairs": len(ab),
        "v4_frames": len(v4frames),
        "v4_v5_pairs": len(v45),
        "reference_boards": len(metrics["references"]),
        "base_reference_boards": len([r for r in metrics["references"] if r.get("kind") == "base"]),
        "macro_reference_boards": len([r for r in metrics["references"] if r.get("kind") == "macro"]),
        "total_bytes": total,
        "total_mib": round(total / 1048576, 2),
        "size_budget_mib": list(SIZE_BUDGET_MIB),
        "size_budget_note": "raised from 30-36 (round 36) to 34-40 (round 37 macros), now 36-40 MiB for round 38: 15 macro frames + 20 v4-before flat frames + 4 new licensed macro reference JPEGs + 4 macro reference boards; task-208 target <= ~40 MiB, prefer 36-39",
        "post_versions": {
            "flat_grey": "untouched render; clear (0.11,0.12,0.14) linear; no post",
            "v4_round37_evidence": "round-37 v4 frames on task-204 sources kept in v4/ for the JPEG-domain v4->v5 source-change comparison; same post parameters as v5",
            "v5_round38": "frames/ = round-36 v3 post chain unchanged (portrait post + depth-CoC DOF) on task-207 frozen sources + 15 macro frames; round-38 changes are SOURCE-ONLY and modest/mixed: soft tip alpha works but recedes visible ends (-8.7%/-5.8% hair-mask coverage, ends recede ~7% frame height); 6-sub-fibre braid + flyaway restraint are subtle at review scale (hair MAD 0.97/0.93, 4.1%/1.49% px >8); dark-stroke mitigation attempted but NOT visibly reduced (dark core at least as dark/wide as v4) + 4 new macro reference boards",
        },
        "aggregate": {
            "studio_mean_luma": round(average([s["mean_luma"] for s in studio]), 4),
            "studio_edge_energy": round(average([s["edge_energy"] for s in studio]), 5),
            "studio_hf_energy": round(average([s["hf_energy"] for s in studio]), 5),
            "studio_local_contrast_8x8": round(average([s["local_contrast_8x8"] for s in studio]), 5),
            "ab_mean_luma_delta_pct": round(average([a["mean_luma_delta_pct"] for a in ab]), 3),
            "ab_edge_energy_ratio": round(average([a["edge_energy_ratio"] for a in ab]), 4),
            "ab_hf_energy_ratio": round(average([a["hf_energy_ratio"] for a in ab]), 4),
            "ab_note": "flat -> v5 (portrait post + depth-CoC DOF) on the hair mask over the 20 flat views; presentation only, no geometry/shading/detail added",
            "v4_v5_note": "round-37 v4 evidence JPEG (task-204 sources, q93) vs round-38 v5 raw (task-207 sources, q93) on the 20 flat views: a JPEG-domain SOURCE-CHANGE comparison (task-207 source changes + JPEG encoding), NOT a post A/B (post parameters are identical in v4 and v5). Positive deltas are not quality scores. Note the source changes are modest/mixed: dark-stroke mitigation did not visibly reduce the dark core; braid/flyaway visual change subtle; tip fade recedes visible ends.",
            "v4_v5_hair_mean_luma_delta_pct": round(average([v["hair"]["mean_luma_delta_pct"] for v in v45]), 4) if v45 else None,
            "v4_v5_hair_edge_energy_ratio": round(average([v["hair"]["edge_energy_ratio"] for v in v45]), 4) if v45 else None,
            "v4_v5_hair_hf_energy_ratio": round(average([v["hair"]["hf_energy_ratio"] for v in v45]), 4) if v45 else None,
            "v4_v5_hair_mean_abs_diff_8bit": round(average([v["hair"]["mean_abs_diff_8bit"] for v in v45]), 3) if v45 else None,
            "v4_v5_hair_mean_abs_diff_8bit_range": ([round(min(v["hair"]["mean_abs_diff_8bit"] for v in v45), 3), round(max(v["hair"]["mean_abs_diff_8bit"] for v in v45), 3)] if v45 else None),
            "v4_v5_background_mean_abs_diff_8bit": round(average([v["background"]["mean_abs_diff_8bit"] for v in v45]), 3) if v45 else None,
            "v4_v5_background_edge_energy_ratio": round(average([v["background"]["edge_energy_ratio"] for v in v45]), 4) if v45 else None,
            "v4_v5_background_hf_energy_ratio": round(average([v["background"]["hf_energy_ratio"] for v in v45]), 4) if v45 else None,
            "v4_mean_luma": round(average([s["mean_luma"] for s in v4frames]), 4),
            "v4_edge_energy": round(average([s["edge_energy"] for s in v4frames]), 5),
            "v4_hf_energy": round(average([s["hf_energy"] for s in v4frames]), 5),
            "macro_studio_mean_luma": round(average([f["studio"]["mean_luma"] for f in macro]), 4),
            "macro_studio_edge_energy": round(average([f["studio"]["edge_energy"] for f in macro]), 5),
            "macro_studio_hf_energy": round(average([f["studio"]["hf_energy"] for f in macro]), 5),
            "macro_hair_pixels_mean": round(average([f["hair_pixels"] for f in macro])),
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
            "dof_hair_protection_note": "every frame (65/65) has dof.hair_pixels_blurred = 0: hair-mask pixels are pinned to CoC 0 before JPEG encoding; depth-CoC only defocuses background, far non-hair subject and near foreground. DOF caveat: hair-only macros (macro-braid/macro-end) blur only the empty clear-colour gradient (no real backdrop); macro-part and base head/backdrop views have a real backdrop, and macro-part non-hair subject blur is 0-149 px (head/scalp essentially sharp). Round-36 raw-RGBA v2->v3 proof: hair mean_abs_diff 0.0, edge/HF ratio 1.000; shipped q94 JPEGs then showed only block-edge bleed (5.11% hair-mask px, max 11/255, 0 after eroding 8 px).",
        },
        "dof_proof_v5": metrics["post"]["dof_v5"],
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
        "honesty": "docs/hair-photorealism.md; studio v5 post (incl. depth-CoC DOF) does not change geometry/physics and is not photorealism evidence; v5=round-36 post unchanged + task-207 sources + 4 new macro reference boards",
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
    expected_total = sum(len(preset_views(p)) for p in presets)
    if len(frames) != expected_total:
        errors.append(f"frame count {len(frames)} != {expected_total} (50 base + 15 macro for 5 macro presets)")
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
            if not (out / "v4" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing round-37 v4 frame {p}-{v}")
    for p in presets:
        if p not in MACRO_PRESETS:
            for v in MACRO_VIEWS:
                if (p, v) in by_key:
                    errors.append(f"macro view present for non-macro preset {p}-{v}")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v4-v5-sheet.jpg", "macro-contact-sheet.jpg"):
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
    if det.get("studio_post") != "studio-v5-depth-dof-macros":
        errors.append(f"determinism studio_post not v5: {det.get('studio_post')}")
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    if len(ab) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"ab pairs {len(ab)} != {len(presets)*len(FLAT_VIEWS)}")
    for row in ab:
        if abs(row["mean_luma_delta_pct"]) > 25.0:
            errors.append(f"unexpected A/B luma shift {row['mean_luma_delta_pct']}")
        if not (0.7 <= row["edge_energy_ratio"] <= 1.4 and 0.7 <= row["hf_energy_ratio"] <= 1.6):
            errors.append(f"post unexpectedly changes detail energies: edge={row['edge_energy_ratio']} hf={row['hf_energy_ratio']}")
    v45 = [f["v5_vs_v4"] for f in frames if "v5_vs_v4" in f]
    if len(v45) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"v4->v5 pairs {len(v45)} != {len(presets)*len(FLAT_VIEWS)}")
    if len([f for f in frames if "v4" in f]) != len(presets) * len(FLAT_VIEWS):
        errors.append("v4 before-frame records count wrong")
    for v in v45:
        if v["hair"]["mean_abs_diff_8bit"] <= 0.05 and v["background"]["mean_abs_diff_8bit"] <= 0.05:
            errors.append("v4->v5 source-change comparison shows no change")
        for side in ("hair", "background"):
            for k in ("edge_energy_ratio", "hf_energy_ratio"):
                if not (0.2 <= v[side][k] <= 3.0):
                    errors.append(f"v4->v5 {side} {k} out of sane range: {v[side][k]}")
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
        errors.append("no out-of-focus non-hair subject pixels (expected far shoulder/neck in closeups)")
    macro = [f for f in frames if f["view"] in MACRO_VIEWS]
    if len(macro) != len(MACRO_PRESETS) * len(MACRO_VIEWS):
        errors.append(f"macro frames {len(macro)} != {len(MACRO_PRESETS)*len(MACRO_VIEWS)}")
    for f in macro:
        if not (0.09 <= f["camera"]["distance_m"] <= 1.15):
            errors.append(f"{f['key']}: macro camera not close ({f['camera']['distance_m']} m)")
        if f["camera"]["fov_deg"] > 25.0:
            errors.append(f"{f['key']}: macro fov too wide ({f['camera']['fov_deg']})")
        if f["hair_only_render"] != (f["view"] != "macro-part"):
            errors.append(f"{f['key']}: macro body inclusion wrong (hair_only={f['hair_only_render']})")
        if f["dof"]["pixels_blurred"] <= 0:
            errors.append(f"{f['key']}: macro has no blurred pixels")
        if f["view"] == "macro-part" and f["dof"]["background_pixels_blurred"] <= 0:
            errors.append(f"{f['key']}: macro-part real backdrop not defocused")
        if f["view"] == "macro-part" and f["dof"]["non_hair_subject_pixels_blurred"] > 200:
            errors.append(f"{f['key']}: macro-part head/scalp unexpectedly defocused ({f['dof']['non_hair_subject_pixels_blurred']} px)")
        if f["hair_pixels"] < 100_000:
            errors.append(f"{f['key']}: macro hair coverage too low ({f['hair_pixels']})")
    if sum(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in macro if f["view"] == "macro-part") <= 0:
        errors.append("macro-part has no blurred non-hair subject pixels (far scalp/crown)")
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
        "base_frames": len([f for f in frames if f["view"] not in MACRO_VIEWS]),
        "macro_frames": len(macro),
        "presets": len(presets),
        "views": len(views),
        "ab_pairs": len(ab),
        "v4_frames": len([f for f in frames if "v4" in f]),
        "v4_v5_pairs": len(v45),
        "dof_diag_images": len(list((out / "dof").glob("*.jpg"))) if (out / "dof").exists() else 0,
        "reference_boards": len(metrics["references"]),
        "base_boards": len([r for r in metrics["references"] if r.get("kind") == "base"]),
        "macro_boards": len([r for r in metrics["references"] if r.get("kind") == "macro"]),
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
    dof = post["dof_v5"]
    dof2 = post["dof_proof_v2_backdrop_layer"]
    face = metrics["best_face_path"]
    refs = metrics["references"]
    ref_base = [r for r in refs if r.get("kind") == "base"]
    ref_macro = [r for r in refs if r.get("kind") == "macro"]
    total = summary["total_bytes"]
    lines = []
    a = lines.append

    def src_hash(path: str) -> str:
        for src in prov["sources"]:
            if src["path"] == path:
                return src["sha256"][:8]
        return "?"

    ribbon_doc_hash = sha256(ROOT / "docs/hair-ribbons.md")[:8]
    ref_stats = [r["reference_whole_image_stats"] for r in refs]
    a("# Hair studio look-dev v5 — macro reference boards, post-polish evidence, honest rubric (task-208, round 38)")
    a("")
    a("> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**")
    a("> These images are an artist-directed hair-shader look-dev exercise, not a photoreal")
    a("> human-hair result; there is no photograph-reference validation, no perceptual score,")
    a("> and no claim of photorealism. Round 38 (v5) keeps the round-36/v4 post chain")
    a("> **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp),")
    a("> rebuilds on the frozen **task-207** sources (soft tapered tip alpha, braid/gathered")
    a("> 6-sub-fibre definition, a dark-crossing-stroke mitigation attempt, flyaway restraint —")
    a("> the braid/stroke/flyaway visual change is subtle, and the dark stroke was NOT visibly")
    a("> reduced; see the honest correction below), keeps")
    a("> the 15 macro views and adds **4 licensed Pexels close-up macro reference boards**")
    a("> (braid/plait, curly strands, hairline/parting roots, wavy ends) next to the 4 base")
    a("> style boards. Round-37 v4 evidence is kept in `v4/`; `v4-v5-sheet.jpg` is a")
    a("> **JPEG-domain source-change before/after, not a post A/B**. Rubric and per-criterion")
    a("> status: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).")
    a("")
    a("## What is new in v5 (round 38)")
    a("")
    a("- **4 new macro reference boards** (in addition to the 4 base style boards) using")
    a("  newly sourced, licensed **Pexels close-up photographs**:")
    a("  - `reference-boards/board-macro-braid.jpg` — `braid-macro-braid` vs Burak Evlivan,")
    a("    *Elegant Bridal Hairstyle with Pearl Accessories* (Pexels 29858713): close-up")
    a("    bridal plait with pearls against skin/wedding dress.")
    a("  - `reference-boards/board-macro-curly.jpg` — `curly-macro-braid` vs Eric QUINONES,")
    a("    *Close-up Portrait of Woman with Curly Hair* (Pexels 35721587): close-up portrait")
    a("    with defined dense curls.")
    a("  - `reference-boards/board-macro-part.jpg` — `chignon-macro-part` vs Vurzie Kim,")
    a("    *A Young Woman Having Her Hair Braided* (Pexels 15576674): close-up of hands")
    a("    braiding roots along a parted scalp.")
    a("  - `reference-boards/board-macro-end.jpg` — `soft-waves-macro-end` vs RDNE Stock")
    a("    project, *Gros plan détaillé de la texture des cheveux blonds ondulés sur un fond")
    a("    clair* (Pexels 6923472): close-up of wavy blonde hair with loose tips on a light")
    a("    backdrop.")
    a("  Each board has the v5 macro frame on the left, the close-up photograph on the")
    a("  right, credit captions and a printed **MISMATCH / NOT A CALIBRATED MATCH** note.")
    a("  All 8 references are licensed under the Pexels License (credited; see")
    a("  `references/CREDITS.md` for authors, titles, URLs, EXIF notes and per-board notes).")
    a("  The macro boards are **qualitative prompts, not calibrated matches**: different")
    a("  person, hair type, lighting, lens, depth of field and post in every pair; no")
    a("  perceptual/similarity score is computed.")
    a("- **Stubble v2 (unchanged from round 37, retuned in task-204)**: 5,600 stubs in")
    a("  1–3-stub follicle clusters from 12,000 candidates; tangent-plane jitter **±0.55 mm/axis")
    a("  primary (≈±0.78 mm radial)** and **±2.25 mm/axis mates (≈±3.18 mm radial)** + 0.04–0.38 mm")
    a("  normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4")
    a("  (60 mm); crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;")
    a("  2,157 scalp triangles / 0.03258 m² post ear/sideburn exclusion; 38,924 verts / 83,172")
    a("  indices ≈2.1% of ribbon verts. See `docs/hair-ribbons.md` for formulas/limits.")
    a("- **Task-207 frozen sources** (round-38 polish, all geometry/alpha/shading — no post")
    a("  change) — **honest result after verifier38 pixel checks**:")
    a("  - *Soft tapered tip alpha* (`1 − 0.85·smoothstep(0.90, 1.0, arc)`): **works** — ends")
    a("    fade into finer tapered translucent wisps and the stacked-tab look is softened; the")
    a("    trade-off is that visible ends **recede/soften**: hair-mask coverage drops")
    a("    soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end")
    a("    179,287→168,963 px (−5.8%), visible ends recede ~7% of frame height. Intentional")
    a("    end softening/cut-shorter effect — NOT \"length unchanged\".")
    a("  - *Braid/gathered 6 sub-fibres* (4→6): code change landed, but the visual change is")
    a("    **subtle / not clearly discernible at review scale** (v4→v5 hair mean abs diff")
    a("    0.97/255, 4.1% of hair-mask px differ by >8/255); the braid still reads as a")
    a("    **twisted ribbon bundle**.")
    a("  - *Dark crossing stroke*: mitigation **attempted** (seam width boost retired, seam")
    a("    exposure lift +0.55, seam root radius ×0.45), but the shipped v5 frames **do NOT show the claimed reduction**: dark core (<0.10 luma px) is at least as dark/wide")
    a("    as v4 — chignon-macro-part 3,572→4,367 (+22%), braid-macro-part 2,289→2,778")
    a("    (+21%), chignon-crown 470→526; broad dark area (<0.20) is slightly smaller")
    a("    (13,229→10,848; crown 3,640→2,477); the same angular dark polyline is present and")
    a("    braid v5 is visibly thicker/longer. True cause remains unconfirmed/open; the thick")
    a("    dark crossing arc stays an unresolved defect. No 3-way A/B evidence was checked in.")
    a("  - *Flyaway restraint*: code reduces input amplitude/direction (direction")
    a("    up·(0.55+0.45r)+side·(r−0.5)·0.65+back·(r−0.5)·0.45; amplitude 4–14 mm; release")
    a("    0.35–0.75; sideways curl 0.18; long-guide ×0.82; extra fly_long radius −0.12 /")
    a("    exposure −0.12 / visibility −0.10; displacement can reach ~1.38× amplitude), but")
    a("    the v5 visual change is **subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px")
    a("    >8) and the **long straight criss-cross strips remain essentially unchanged**.")
    a("  See `docs/hair-ribbons.md` Round-38 section for formulas and the rubric for the")
    a("  conservative status.")
    a("- **v4-before in `v4/` + `v4-v5-sheet.jpg`**: the round-37 v4 frames (task-204")
    a("  sources, q93) are kept in `v4/` (20 flat views) and paired with the new v5 frames.")
    a("  Post parameters are identical between v4 and v5, and both sides are q93 JPEG for")
    a("  the base flat views, so this is a **JPEG-domain source-change comparison**")
    a("  (task-207 sources + JPEG), **not** a post A/B and not a DOF proof.")
    a("- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra")
    a("  single-sample 1x `Depth32Float` pass per view (same renderer/geometry/camera/")
    a("  clear/draws; the renderer does not retain its MSAA depth), copied to a MAP_READ")
    a("  buffer (256-byte-padded rows), linearised (near 0.01 m, far 10 m), focus = camera")
    a("  target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`, v4 pixels")
    a("  blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc. Hair-mask")
    a("  pixels are pinned to CoC 0 before JPEG encoding; in-focus face/eyes stay sharp;")
    a("  far background, far non-hair subject and near foreground are defocused. All")
    a(f"  **{agg['dof_frames_with_depth']}/65 frames** report `hair_pixels_blurred = 0`;")
    a(f"  mean blurred pixels {agg['dof_pixels_blurred_mean']:.0f}/frame;")
    a(f"  {agg['dof_non_hair_subject_pixels_blurred_total']} far/near non-hair subject pixels blurred in total;")
    a(f"  focus range {agg['dof_focus_m_range'][0]}–{agg['dof_focus_m_range'][1]} m; macro cameras")
    a(f"  {agg['macro_camera_distance_m_range'][0]}–{agg['macro_camera_distance_m_range'][1]} m at {agg['macro_fov_deg']:.0f} deg (bbox-refit).")
    a("  **DOF caveat**: \"background defocused\" is meaningful only where a real backdrop")
    a("  exists (base views incl. the head/backdrop and `macro-part`); the hair-only macros")
    a("  (`macro-braid`, `macro-end`) only blur the empty clear-colour gradient field. In")
    a("  `macro-part` the blurred non-hair subject area is tiny (0–149 px at the far")
    a("  crown/scalp rim), so the head/scalp is essentially sharp, not defocused.")
    a("- **DOF history / JPEG caveat (round 36)**: the raw-RGBA v2→v3 proof was hair")
    a("  mean-abs-diff 0.0/255 and hair edge/HF ratio 1.000 in every pair; shipped q94")
    a("  JPEGs showed only block-edge bleed at hair edges (5.11% hair-mask px differ, max")
    a("  11/255, 0 after eroding 8 px; interior identical). In v5 there is no v2 pair;")
    a("  hair protection is structural (CoC pinned 0) and recorded per frame.")
    a("- **No new post parameters, no new material/lighting changes, no fake detail**:")
    a("  no sharpening, cloning, texture synthesis, AI detail, post-space pores or copied")
    a("  photos; no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–37.")
    a("")
    a("## What is here")
    a("")
    a(f"- `frames/<preset>-<view>.jpg` — **{summary['frames']} v5 frames** (50 base + 15")
    a(f"   macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q93 (macro q86).")
    a(f"- `contact-sheet.jpg` — 10 presets x 5 base views (v5);")
    a("  `macro-contact-sheet.jpg` — 5 macro presets x 3 macro views (v5).")
    a("- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;")
    a("  `ab-sheet.jpg` = flat vs v5 pairs (back, closeup).")
    a("- `v4/<preset>-<view>.jpg` — 20 round-37 v4 frames (task-204 sources, q93);")
    a("  `v4-v5-sheet.jpg` = round-37 v4 vs round-38 v5 pairs (JPEG-domain source-change")
    a("  comparison; post unchanged).")
    a("- `dof/{depth,coc}-<key>.jpg` — depth (near = bright) and CoC (bright = max blur) maps")
    a("  for 6 keys: " + ", ".join(DOF_KEYS) + ".")
    a("- `reference-boards/board-<style>.jpg` — **8 boards**: 4 base style boards (`braid`,")
    a("  `soft-waves`, `curly`, `chignon`) + 4 new macro close-up boards (`macro-braid`,")
    a("  `macro-curly`, `macro-part`, `macro-end`); v5 render left, licensed Pexels photo")
    a("  right, credit captions + printed mismatch note.")
    a("- `references/` — 8 Pexels JPEGs + `CREDITS.md` (authors, titles, URLs, license, EXIF")
    a("  notes, per-board mismatch notes).")
    a("- `metrics.json` — per-frame cameras/DOF stats/hair-mask stats/flat→v5 A/B/v4→v5")
    a("  source-change comparison, macro aggregates, reference records (base + macro), DOF")
    a("  proof, bloom/halation, determinism, post params, face path + skin verification.")
    a("- `summary.json`, `provenance.json`, `README.md`, `logs/`.")
    a("")
    a("## Presets and views / reference mapping")
    a("")
    a("Presets: " + ", ".join(f"`{p}`" for p in summary["presets"]) + ".")
    a("")
    a("Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`")
    a("(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),")
    a("`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,")
    a("wolf-cut only): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only")
    a("tip cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).")
    a("Macro cameras are refit from the actual framed hair-subset bounds (bbox centre,")
    a("whole subset inside the frame with margin; 0.27–0.72 m, 24 deg).")
    a("")
    a("Reference boards: base = style-level pairs (braid-detail, soft-waves-detail,")
    a("curly-closeup, chignon-crown); macro = close-up pairs (braid-macro-braid,")
    a("curly-macro-braid, chignon-macro-part, soft-waves-macro-end).")
    a("")
    a("## A/B and before/after results (descriptive, not perceptual scores)")
    a("")
    a(f"- **flat → v5** over the 20 flat pairs: mean hair-mask luma shift **{agg['ab_mean_luma_delta_pct']:+.2f}%**,")
    a(f"  edge ratio **{agg['ab_edge_energy_ratio']:.3f}**, HF ratio **{agg['ab_hf_energy_ratio']:.3f}** (grain + bloom + tone;")
    a("  no sharpening or added structure).")
    v45 = [f for f in metrics["frames"] if "v5_vs_v4" in f]
    if v45:
        a("- **v4 → v5** (round-37 v4 JPEG evidence on task-204 sources vs round-38 v5 on task-207")
        a("  sources; **JPEG-domain source-change comparison, NOT a post A/B**): hair mean-luma")
        a(f"  change **{agg['v4_v5_hair_mean_luma_delta_pct']:+.2f}%**, hair edge ratio **{agg['v4_v5_hair_edge_energy_ratio']:.3f}**, HF ratio")
        a(f"  **{agg['v4_v5_hair_hf_energy_ratio']:.3f}**, hair mean abs diff {agg['v4_v5_hair_mean_abs_diff_8bit']:.2f}/255 (range")
        a(f"  {agg['v4_v5_hair_mean_abs_diff_8bit_range'][0]:.2f}–{agg['v4_v5_hair_mean_abs_diff_8bit_range'][1]:.2f}); background mean abs diff")
        a(f"  {agg['v4_v5_background_mean_abs_diff_8bit']:.2f}/255, background edge ratio {agg['v4_v5_background_edge_energy_ratio']:.3f}, HF ratio")
        a(f"  {agg['v4_v5_background_hf_energy_ratio']:.3f}. Deltas include task-207 source/alpha/shading changes and JPEG")
        a("  differences; they are not evidence that v5 post is better.")
    else:
        a("- **v4 → v5**: no v4 before-frames present in this partial/debug run.")
    a(f"- **DOF integrity**: {agg['dof_frames_with_depth']}/65 frames report 0 hair pixels blurred; {agg['dof_pixels_blurred_mean']:.0f}")
    a(f"  pixels/frame blurred on average; {agg['dof_non_hair_subject_pixels_blurred_total']} far/near non-hair subject pixels;")
    a(f"  v2 backdrop-layer proof (round 35): HF ratio {dof2['hf_energy_ratio']:.3f}, edge {dof2['edge_energy_ratio']:.3f}.")
    a("")
    a("Hair-mask diagnostics over the 65 v5 frames (Rec.709, 0..1):")
    a("")
    a(f"- mean luma {min(f['studio']['mean_luma'] for f in metrics['frames']):.3f}–{max(f['studio']['mean_luma'] for f in metrics['frames']):.3f} (aggregate {agg['studio_mean_luma']:.3f})")
    a(f"- edge energy {min(f['studio']['edge_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['edge_energy'] for f in metrics['frames']):.4f} (aggregate {agg['studio_edge_energy']:.4f})")
    a(f"- high-frequency energy {min(f['studio']['hf_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['hf_energy'] for f in metrics['frames']):.4f} (aggregate {agg['studio_hf_energy']:.4f})")
    a(f"- 8x8 local contrast {min(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}–{max(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f} (aggregate {agg['studio_local_contrast_8x8']:.4f})")
    a(f"- macro frames: hair pixels mean {agg['macro_hair_pixels_mean']:.0f}; mean luma {agg['macro_studio_mean_luma']:.3f}; edge {agg['macro_studio_edge_energy']:.4f}; HF {agg['macro_studio_hf_energy']:.4f}")
    a("")
    if ref_stats:
        a("Reference whole-image statistics (face/background/model included, NOT directly comparable")
        a(f"to hair-mask render stats): mean luma {min(s['mean_luma'] for s in ref_stats):.3f}–{max(s['mean_luma'] for s in ref_stats):.3f}; edge energy")
        a(f"{min(s['edge_energy'] for s in ref_stats):.4f}–{max(s['edge_energy'] for s in ref_stats):.4f}; high-frequency energy {min(s['hf_energy'] for s in ref_stats):.4f}–{max(s['hf_energy'] for s in ref_stats):.4f};")
        a(f"8x8 local contrast {min(s['local_contrast_8x8'] for s in ref_stats):.4f}–{max(s['local_contrast_8x8'] for s in ref_stats):.4f}. The reference")
        a("photographs are much softer than the crisp ribbon renders; framing and masking differ.")
        a("No perceptual metric or user study was run.")
    else:
        a("Reference statistics: no reference boards present in this partial/debug run.")
    a("")
    a("## Reference boards — licensed photographs, NOT calibrated matches")
    a("")
    a("### Base style boards (4)")
    a("")
    a("| board | render frame | reference | author | source | license |")
    a("|---|---|---|---|---|---|")
    for r in ref_base:
        a(f"| {r['style']} | `{r['render_key']}` | `{r['reference_file'].split('/')[-1]}` | {r['author']} | {r['source_url']} | Pexels License |")
    a("")
    a("### NEW macro close-up boards (4, round 38)")
    a("")
    a("| board | render frame | reference | author | source | license |")
    a("|---|---|---|---|---|---|")
    for r in ref_macro:
        a(f"| {r['style']} | `{r['render_key']}` | `{r['reference_file'].split('/')[-1]}` | {r['author']} | {r['source_url']} | Pexels License |")
    a("")
    a("All 8 photos are from Pexels (Pexels License: free to use, attribution not required,")
    a("credited here). `references/CREDITS.md` has the full table, per-board mismatch notes,")
    a("EXIF notes and license notes. The new macro boards explicitly say **not calibrated:**")
    a("**different person, hair type, lighting, lens, depth of field and post**. The macro")
    a("pairs are more comparable in framing (close-up hair detail) than the base boards,")
    a("but they are still qualitative rubric prompts — not calibrated matches, not a")
    a("similarity score, not perceptual validation, not evidence of photorealism. No")
    a("macro-reference photographs match the synthetic groom/preset exactly; the reference")
    a("for `macro-part` is a braiding-at-the-roots photo (hands, different hair/skin), and")
    a("`macro-curly` is a face-included portrait; mismatch notes say so on the boards.")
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
    a(f"1x depth pass active): flat identical = **{det.get('flat_bytes_identical')}**, v5 studio identical =")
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
    a("python3 tools/test_hair_lookdev.py                    # manifest/docs/determinism tests")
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
    a("  current tree as external non-hair files change (verifier38 saw 23 recorded vs 24 current).")
    a("- Round-38 lookdev was built on the FROZEN task-207 sources (see provenance for hashes:")
    a(f"  hair_ribbons.rs {src_hash('crates/voxy_demos/src/hair_ribbons.rs')}…, hair_scalp.rs {src_hash('crates/voxy_demos/src/hair_scalp.rs')}…,")
    a(f"  female_hair.rs {src_hash('crates/voxy_demos/src/female_hair.rs')}…, hair_ribbons.wgsl {src_hash('crates/voxy_demos/src/hair_ribbons.wgsl')}…,")
    a(f"  docs/hair-ribbons.md {ribbon_doc_hash}… — includes the round-36/37/38 lookdev addenda).")
    a("  The full 46-preset gallery rebuild is task-207's own evidence; this directory is the")
    a("  selected studio look-dev refresh.")
    a(f"- Evidence size: **{summary['total_mib']} MiB** ({total:,} bytes; raised budget")
    a(f"  {SIZE_BUDGET_MIB[0]:.0f}–{SIZE_BUDGET_MIB[1]:.0f} MiB, task-208 target <= ~40 MiB, prefer 36–39).")
    a("- Files are JPEG (base frames q93, macro frames q86, sheets q92, reference boards q91,")
    a("  DOF diagnostics q90) because low-amplitude grain makes lossless PNG much larger; the")
    a("  round-37 `v4/` evidence was q93, so the v4→v5 JPEG-domain comparison is q93-to-q93")
    a("  for base views. Frames are rendered evidence, not lossless masters.")
    a("")
    a("## Known limitations / gaps")
    a("")
    a("- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion")
    a("  status, observed macro/close-up defects and what would be required. Round-38")
    a("  polish/presentation/macro framing cannot make the geometry, optics or head photographic.")
    a("- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,")
    a("  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,")
    a("  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not")
    a("  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far")
    a("  background/far subject/near foreground defocused. Hair-only macros blur only the")
    a("  clear-colour gradient; macro-part head/scalp is essentially sharp (0–149 px).")
    a("- Bloom/halation are image-space approximations of light scatter, not measured lens")
    a("  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material")
    a("  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–37.")
    a("- **Round-38 polish is modest and mixed**: the soft tip fade works but recedes/softens")
    a("  visible ends (coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends")
    a("  recede ~7% frame height); the 6-sub-fibre braid and flyaway restraint are code")
    a("  changes with a **subtle** visual effect at review scale (hair MAD 0.97 / 0.93 per")
    a("  255; 4.1% / 1.49% px >8), and the long straight criss-cross flyaway strips remain")
    a("  essentially unchanged; the dark crossing stroke was NOT visibly reduced (see §What")
    a("  is new and rubric).")
    a("- **Macro views are honest close-ups, not a fix**: they make the stubble dashes,")
    a("  strand striping, pale/forked tips, fringe roots, scalp gaps, the still-visible pink band")
    a("  of scalp with dashes over it, a pre-existing **dark crossing ribbon stroke** across")
    a("  the forehead/parting seam (mitigation attempted in round 38 but NOT visibly reduced:")
    a("  dark core at least as dark/wide as v4; the thick dark crossing arc remains an")
    a("  unresolved defect), and mannequin skin easier to judge (see rubric). `macro-end` on")
    a("  chignon frames the tucked bun, not loose ends. `macro-braid` is a 24 deg close lens")
    a(f"  ({agg['macro_camera_distance_m_range'][0]}–{agg['macro_camera_distance_m_range'][1]} m), not a true 1:1 macro.")
    a("  The new macro reference photos still differ in person/lighting/lens/post; they are")
    a("  not calibrated matches and do not validate photorealism.")
    a("- Generated eyes/complexion path is active; pore/microheight/roughness data reaches")
    a("  the body shader (verified), but the head/skin still read as a synthetic mannequin")
    a("  (atlas resolution, analytic BSDF, no SSS/expression, sparse brows/lashes).")
    a("- Reference boards are qualitative and mismatched in pose/lighting/colour; no")
    a("  perceptual similarity metric or user study was run.")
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
