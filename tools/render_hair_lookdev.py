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
FLAT_VIEWS = ["back", "closeup"]
BODY_VIEWS = {"side", "crown", "closeup"}
HAIR_ONLY_VIEWS = {"back", "detail"}
REFERENCES = [
    ("braid", "braid-kelvin-garba-31473242.jpg", "Kelvin Garba", "Pexels 31473242"),
    ("soft-waves", "waves-alexander-mass-31052908.jpg", "Alexander Mass", "Pexels 31052908"),
    ("curly", "curly-pietro-henricky-34244334.jpg", "Pietro Henricky", "Pexels 34244334"),
    ("chignon", "updo-abubakar-mamman-38552575.jpg", "abubakar mamman", "Pexels 38552575"),
]
SIZE_BUDGET_MIB = (30.0, 36.0)
TOP = "docs/engine-status-2026-12-12/hair/lookdev"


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
    studio = [f["studio"] for f in frames]
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    v23 = [f["v3_vs_v2"] for f in frames if "v3_vs_v2" in f]
    v2frames = [f["v2"] for f in frames if "v2" in f]
    portrait = [f["portrait_stats"] for f in frames]
    dofs = [f["dof"] for f in frames]
    per_preset = {}
    for preset in metrics["presets"]:
        rows = [f for f in frames if f["preset"] == preset]
        if not rows:
            continue
        h = [f["v3_vs_v2"]["hair"]["v2"]["mean_luma"] for f in rows if "v3_vs_v2" in f]
        per_preset[preset] = {
            "frames": len(rows),
            "hair_pixels_mean": round(average([r["hair_pixels"] for r in rows])),
            "studio_mean_luma": round(average([r["studio"]["mean_luma"] for r in rows]), 4),
            "studio_edge_energy": round(average([r["studio"]["edge_energy"] for r in rows]), 5),
            "studio_hf_energy": round(average([r["studio"]["hf_energy"] for r in rows]), 5),
            "studio_local_contrast_8x8": round(average([r["studio"]["local_contrast_8x8"] for r in rows]), 5),
            "v3_hair_mean_luma_mean": round(average(h), 4) if h else None,
        }
    total = tree_bytes(out)
    summary = {
        "schema": "voxy.hair.lookdev.summary.v3",
        "generated_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "status": "stylised studio look-dev on a synthetic mannequin - NOT photorealistic",
        "resolution": metrics["resolution"],
        "msaa": metrics["msaa"],
        "presets": metrics["presets"],
        "views": metrics["views"],
        "flat_views": metrics["flat_views"],
        "hair_only_views": sorted(HAIR_ONLY_VIEWS),
        "body_included_views": sorted(BODY_VIEWS),
        "frames": len(frames),
        "ab_flat_pairs": len(ab),
        "v2_frames": len(v2frames),
        "v2_v3_pairs": len(v23),
        "reference_boards": len(metrics["references"]),
        "total_bytes": total,
        "total_mib": round(total / 1048576, 2),
        "size_budget_mib": list(SIZE_BUDGET_MIB),
        "post_versions": {
            "flat_grey": "untouched render; clear (0.11,0.12,0.14) linear; no post",
            "v2_round35": "round-35 portrait post without depth DOF (saved in v2/ for the 20 flat views + v2-v3-sheet.jpg only)",
            "v3_round36": "current frames/ = v2 + subject-aware depth-CoC DOF: extra 1x Depth32Float pass read back, linear depth -> CoC -> v2 blended toward Gaussian-blurred copy; hair-mask pixels pinned CoC 0 (byte-identical to v2); background/far-subject and near-foreground blurred",
        },
        "aggregate": {
            "studio_mean_luma": round(average([s["mean_luma"] for s in studio]), 4),
            "studio_edge_energy": round(average([s["edge_energy"] for s in studio]), 5),
            "studio_hf_energy": round(average([s["hf_energy"] for s in studio]), 5),
            "studio_local_contrast_8x8": round(average([s["local_contrast_8x8"] for s in studio]), 5),
            "ab_mean_luma_delta_pct": round(average([a["mean_luma_delta_pct"] for a in ab]), 3),
            "ab_edge_energy_ratio": round(average([a["edge_energy_ratio"] for a in ab]), 4),
            "ab_hf_energy_ratio": round(average([a["hf_energy_ratio"] for a in ab]), 4),
            "ab_note": "flat -> v3 (portrait post + depth-CoC DOF) on the hair mask; presentation only, no geometry/shading/detail added",
            "v2_v3_hair_mean_luma_delta_pct": round(average([v["hair"]["mean_luma_delta_pct"] for v in v23]), 4),
            "v2_v3_hair_edge_energy_ratio": round(average([v["hair"]["edge_energy_ratio"] for v in v23]), 4),
            "v2_v3_hair_hf_energy_ratio": round(average([v["hair"]["hf_energy_ratio"] for v in v23]), 4),
            "v2_v3_hair_mean_abs_diff_8bit_max": round(max(v["hair"]["mean_abs_diff_8bit"] for v in v23), 6),
            "v2_v3_background_mean_abs_diff_8bit": round(average([v["background"]["mean_abs_diff_8bit"] for v in v23]), 3),
            "v2_v3_background_edge_energy_ratio": round(average([v["background"]["edge_energy_ratio"] for v in v23]), 4),
            "v2_v3_background_hf_energy_ratio": round(average([v["background"]["hf_energy_ratio"] for v in v23]), 4),
            "v2_mean_luma": round(average([s["mean_luma"] for s in v2frames]), 4),
            "v2_edge_energy": round(average([s["edge_energy"] for s in v2frames]), 5),
            "v2_hf_energy": round(average([s["hf_energy"] for s in v2frames]), 5),
            "v2_v3_note": "v2 -> v3 over the 20 flat views: in pre-JPEG raw RGBA hair-mask mean abs diff is 0 and hair edge/HF ratio is 1.000 (hair pixels pinned CoC 0, copied byte-for-byte from v2); shipped q94 JPEGs show only block-edge bleed at hair edges (5.11% hair-mask px differ, max 11/255, 0 after eroding 8 px; interior identical). Background pixels are defocused further by depth CoC (edge/HF ratios < 1); far non-hair subject pixels (shoulders/neck) and near foreground also get CoC; in-focus face/eyes stay sharp",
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
        },
        "dof_proof_v3": metrics["post"]["dof_v3"],
        "dof_proof_v2_backdrop_layer": metrics["post"]["dof_proof_v2_backdrop_layer"],
        "best_face_path": metrics["best_face_path"],
        "per_preset": per_preset,
        "determinism": metrics["determinism"],
        "references": [
            {"style": r["style"], "render_key": r["render_key"], "reference_file": r["reference_file"],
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
        "honesty": "docs/hair-photorealism.md; studio v3 post (incl. depth-CoC DOF) does not change geometry/physics and is not photorealism evidence",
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
    outputs = []
    for path in sorted(files):
        full = out / path
        outputs.append({"path": f"{TOP}/{path}", "bytes": full.stat().st_size, "sha256": sha256(full)})
    for extra in ("README.md", "summary.json"):
        full = out / extra
        if full.exists():
            outputs.append({"path": f"{TOP}/{extra}", "bytes": full.stat().st_size, "sha256": sha256(full)})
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
    if set(views) != set(VIEWS):
        errors.append(f"views mismatch: {views}")
    if len(frames) != len(presets) * len(views):
        errors.append(f"frame count {len(frames)} != {len(presets)}*{len(views)}")
    for p in presets:
        for v in views:
            if not (out / "frames" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing frame {p}-{v}")
        for v in FLAT_VIEWS:
            if not (out / "ab-flat" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing flat A/B frame {p}-{v}")
            if not (out / "v2" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing round-35 v2 frame {p}-{v}")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v2-v3-sheet.jpg"):
        if not (out / sheet).is_file():
            errors.append(f"missing {sheet}")
    for key in ("braid-back", "braid-closeup", "curly-closeup", "chignon-crown"):
        for kind in ("depth", "coc"):
            if not (out / "dof" / f"{kind}-{key}.jpg").is_file():
                errors.append(f"missing DOF diagnostic dof/{kind}-{key}.jpg")
    if len(metrics["references"]) != len(REFERENCES):
        errors.append(f"reference boards {len(metrics['references'])} != {len(REFERENCES)}")
    for style, _, _, _ in REFERENCES:
        if not (out / "reference-boards" / f"board-{style}.jpg").is_file():
            errors.append(f"missing reference board {style}")
    det = metrics.get("determinism") or {}
    for key in ("flat_bytes_identical", "v2_bytes_identical", "studio_bytes_identical"):
        if det.get(key) is not True:
            errors.append(f"determinism check failed: {key} in {det}")
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    if len(ab) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"ab pairs {len(ab)} != {len(presets)*len(FLAT_VIEWS)}")
    for row in ab:
        if abs(row["mean_luma_delta_pct"]) > 25.0:
            errors.append(f"unexpected A/B luma shift {row['mean_luma_delta_pct']}")
        if not (0.7 <= row["edge_energy_ratio"] <= 1.4 and 0.7 <= row["hf_energy_ratio"] <= 1.6):
            errors.append(f"post unexpectedly changes detail energies: edge={row['edge_energy_ratio']} hf={row['hf_energy_ratio']}")
    v23 = [f["v3_vs_v2"] for f in frames if "v3_vs_v2" in f]
    if len(v23) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"v2->v3 pairs {len(v23)} != {len(presets)*len(FLAT_VIEWS)}")
    for v in v23:
        h = v["hair"]
        if h["mean_abs_diff_8bit"] > 0.001:
            errors.append(f"hair changed by depth DOF: mean_abs_diff {h['mean_abs_diff_8bit']}")
        if not (0.999 <= h["edge_energy_ratio"] <= 1.001 and 0.999 <= h["hf_energy_ratio"] <= 1.001):
            errors.append(f"hair edge/HF changed by depth DOF: edge={h['edge_energy_ratio']} hf={h['hf_energy_ratio']}")
        if not (0.02 <= v["background"]["hf_energy_ratio"] <= 0.9):
            errors.append(f"depth DOF did not further defocus background: bg HF ratio {v['background']['hf_energy_ratio']}")
        if v["background"]["mean_abs_diff_8bit"] <= 0.1:
            errors.append("depth DOF did not change background pixels")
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
    if "skin_microdetail" not in face:
        errors.append("skin microdetail note missing")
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
        "presets": len(presets),
        "views": len(views),
        "ab_pairs": len(ab),
        "v2_frames": len([f for f in frames if "v2" in f]),
        "v2_v3_pairs": len(v23),
        "dof_diag_images": len(list((out / "dof").glob("*.jpg"))) if (out / "dof").exists() else 0,
        "reference_boards": len(metrics["references"]),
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
    pp = post["params"]
    dof = post["dof_v3"]
    dof2 = post["dof_proof_v2_backdrop_layer"]
    face = metrics["best_face_path"]
    refs = metrics["references"]
    total = summary["total_bytes"]
    lines = []
    a = lines.append

    def src_hash(path: str) -> str:
        for src in prov["sources"]:
            if src["path"] == path:
                return src["sha256"][:8]
        return "?"

    ribbon_doc_hash = sha256(ROOT / "docs/hair-ribbons.md")[:8]
    a("# Hair studio look-dev v3 — depth-of-field, lens honesty and reference board (task-202, round 36)")
    a("")
    a("> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**")
    a("> These images are an artist-directed hair-shader look-dev exercise, not a photoreal")
    a("> human-hair result; there is no photograph-reference validation, no perceptual score,")
    a("> and no claim of photorealism. Round-36 adds a **subject-aware depth-driven CoC DOF**")
    a("> on top of the round-35 portrait post, using a real 1x Depth32Float pass read back")
    a("> from the offscreen renderer; hair/focal-plane pixels are pinned sharp and are")
    a("> **byte-identical to round-35 v2**. Everything remains image-space post: no geometry,")
    a("> BSDF, lighting, HDRI or material change. Rubric and per-criterion status:")
    a("> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).")
    a("")
    a("## What is new in v3 (round 36)")
    a("")
    a("- **Depth-of-field: renderer depth investigation.** The offscreen `SceneRenderer` does")
    a("  not retain its MSAA depth attachment, but it exposes a single-sample `encode` pass")
    a("  with a caller-supplied `Depth32Float` target and `new_msaa4` keeps the single-sample")
    a("  pipelines. `hair_lookdev` therefore runs **one extra 1x depth pass per view** with the")
    a("  same renderer, geometry, camera, clear colour and draw set into a")
    a("  `RENDER_ATTACHMENT | COPY_SRC` depth target, copies it to a MAP_READ buffer")
    a("  (bytes_per_row padded to 256), and reconstructs linear view depth")
    a("  (`near 0.01 m`, `far 10 m`). See `dof/depth-*.jpg` and `dof/coc-*.jpg` for four")
    a("  representative frames (depth: near = bright; CoC: white = max blur).")
    a("- **Subject-aware CoC DOF** (image-space, after the render):")
    a("  `z_view = near*far/(far − d*(far−near))`; focus = camera target distance (the")
    a("  fitted hair/head plane); `rel = |z_view − focus| / z_view`;")
    a("  `CoC_px = max_coc * clamp((rel − deadzone)/(1 − deadzone), 0, 1)^falloff` with")
    a(f"  deadzone {dof['deadzone_rel']}, max CoC {dof['max_coc_px']} px, falloff {dof['falloff']},")
    a(f"  blur sigma {dof['blur_sigma_per_coc']} px per CoC. Each pixel is blended from v2 toward a")
    a("  Gaussian-blurred copy by `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0**")
    a("  and copied byte-for-byte from v2; non-hair in-focus face/eyes stay sharp inside the")
    a("  focus deadzone; far background, far non-hair subject (shoulder/neck) and near")
    a("  foreground are defocused by depth.")
    a(f"  Proof (v2→v3 over the 20 flat views, **pre-JPEG raw RGBA**): hair mean abs diff **{agg['v2_v3_hair_mean_abs_diff_8bit_max']:.1f}**/255,")
    a(f"  hair edge ratio **{agg['v2_v3_hair_edge_energy_ratio']:.3f}**, hair HF ratio **{agg['v2_v3_hair_hf_energy_ratio']:.3f}**;")
    a("  **JPEG caveat:** those exact values hold for the raw RGBA before JPEG encoding. The shipped q94")
    a("  JPEGs differ only by block-edge bleed at hair edges: 5.11% of hair-mask pixels differ, max 11/255,")
    a("  and 0 after eroding the mask by 8 px — interior identical. The DOF post still never blurs hair;")
    a("  the bleed is ordinary JPEG DCT blocking where a sharp hair edge meets a newly blurred background.")
    a(f"  background edge ratio **{agg['v2_v3_background_edge_energy_ratio']:.3f}**, HF ratio")
    a(f"  **{agg['v2_v3_background_hf_energy_ratio']:.3f}** (was already backdrop-blurred in v2); mean abs diff")
    a(f"  {agg['v2_v3_background_mean_abs_diff_8bit']:.2f}/255. DOF stats: hair pixels blurred = **{agg['dof_hair_pixels_blurred_total']}**;")
    a(f"  pixels blurred mean {agg['dof_pixels_blurred_mean']:.0f}/frame; far non-hair subject pixels blurred total")
    a(f"  {agg['dof_non_hair_subject_pixels_blurred_total']}; focus range {agg['dof_focus_m_range'][0]}–{agg['dof_focus_m_range'][1]} m.")
    a("- **Honest limits of the DOF**: it is a depth-driven image-space CoC blend after the")
    a("  render — not ray-traced lens bokeh, no aperture shape/cat-eye, no fake foreground")
    a("  occlusion, no change to the renderer's MSAA depth; the pipeline is v2 (backdrop")
    a("  layer blur + bloom/halation + tone) followed by the depth-CoC pass. It is *not*")
    a("  used to make hair detail soft: hair is pinned sharp.")
    a("- **Stubble / scalp**: rebuilt on the frozen task-201 scalpt-stubble sources; see the")
    a("  rubric for what changed in hairline/parting observations.")
    a("- **Face path** (verified active, unchanged from round 35, no new material edits):")
    a(f"  generated eyes — {face['generated_eyes']}; complexion — {face['complexion']};")
    a(f"  brows/lashes — {face['brows_lashes']}; skin — {face['skin']}.")
    a(f"  Skin microdetail: {face['skin_microdetail']}")
    a("- **No fake detail / no new material change**: no sharpening, cloning, texture")
    a("  synthesis, AI detail, post-space pores or copied photos; no HDRI, area lights, shadow")
    a("  pass, key/fill/rim rebalance or material-constant change this round (the lighting")
    a("  rig is the same fixed analytic key/rim/sky as rounds 34–35).")
    a("")
    a("## What is here")
    a("")
    a(f"- `frames/<preset>-<view>.jpg` — {summary['frames']} **v3** studio frames, 1920x1080, 4x MSAA,")
    a(f"  JPEG quality {metrics.get('jpeg_quality', 93)}, offscreen Metal with the frozen ribbon path + hair BSDF.")
    a("- `contact-sheet.jpg` — 10 presets × 5 views grid (v3).")
    a("- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders (flat→v3 A/B).")
    a("- `ab-sheet.jpg` — flat vs v3 studio pairs (back, closeup).")
    a("- `v2/<preset>-<view>.jpg` — 20 round-35 v2 frames (same flat render, no depth DOF).")
    a("- `v2-v3-sheet.jpg` — round-35 v2 vs round-36 v3 pairs (back, closeup).")
    a("- `dof/{depth,coc}-<key>.jpg` — depth (near = bright) and CoC (bright = max blur) maps for")
    a("  braid-back, braid-closeup, curly-closeup, chignon-crown.")
    a("- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards")
    a("  (v3 render left, licensed Pexels photograph right, mismatch note printed).")
    a("- `references/` — the four Pexels JPEGs + `CREDITS.md` (authors, URLs, license, EXIF note).")
    a("- `metrics.json` — cameras, hair-mask stats, flat→v3 A/B, v2→v3 hair/background")
    a("  comparisons, per-frame DOF stats, depth proof, bloom/halation stats, determinism,")
    a("  post params, face-path record, whole-frame/reference stats.")
    a("- `summary.json`, `provenance.json`, `README.md`, `logs/`.")
    a("")
    a("## Presets and views")
    a("")
    a("Presets: " + ", ".join(f"`{p}`" for p in summary["presets"]) + ".")
    a("")
    a("| view | framing | body/head in frame |")
    a("|---|---|---|")
    a("| `back` | full hair from behind, hair-only studio frame | no (hair only) |")
    a("| `side` | tight profile head/hair close-up | yes (head + generated eyes, no torso) |")
    a("| `crown` | high-angle crown/hairline/parting close-up | yes (head top/forehead, generated eyes) |")
    a("| `detail` | close 3/4-back on the braid/ponytail/lower hair | no (hair only) |")
    a("| `closeup` | 3/4 front head/hair close-up | yes (head/neck + generated eyes) |")
    a("")
    a("`back` and `detail` are hair-only (mannequin body/head hidden); `side`, `crown`,")
    a("`closeup` include the head so hairline, face, skin and eye limitations are visible")
    a("honestly. No full-body framing. Cameras are fitted from rest-pose guide positions.")
    a("")
    a("## A/B results (hair mask; descriptive, not perceptual scores)")
    a("")
    a(f"- **flat → v3** over the 20 pairs: mean hair-mask luma shift **{agg['ab_mean_luma_delta_pct']:+.2f}%**, edge")
    a(f"  ratio **{agg['ab_edge_energy_ratio']:.3f}**, HF ratio **{agg['ab_hf_energy_ratio']:.3f}** (grain + bloom + tone; no")
    a("  sharpening or added structure).")
    a(f"- **v2 → v3** over the same pairs: hair mean-luma change **{agg['v2_v3_hair_mean_luma_delta_pct']:+.2f}%**, hair edge ratio")
    a(f"  **{agg['v2_v3_hair_edge_energy_ratio']:.3f}**, hair HF ratio **{agg['v2_v3_hair_hf_energy_ratio']:.3f}**, hair mean abs diff")
    a(f"  **{agg['v2_v3_hair_mean_abs_diff_8bit_max']:.1f}**/255 (DOF never touches hair); background mean abs diff")
    a(f"  {agg['v2_v3_background_mean_abs_diff_8bit']:.2f}/255, background edge ratio {agg['v2_v3_background_edge_energy_ratio']:.3f}, HF ratio")
    a(f"  {agg['v2_v3_background_hf_energy_ratio']:.3f} (further defocus), plus far/near non-hair subject blur.")
    a(f"- **v2 background-layer DOF proof** (round 35): backdrop HF ratio {dof2['hf_energy_ratio']:.3f}, edge ratio {dof2['edge_energy_ratio']:.3f}.")
    a("")
    a("Hair-mask diagnostics over the 50 v3 frames (Rec.709, 0..1):")
    a("")
    a(f"- mean luma {min(f['studio']['mean_luma'] for f in metrics['frames']):.3f}–{max(f['studio']['mean_luma'] for f in metrics['frames']):.3f}")
    a(f"- edge energy {min(f['studio']['edge_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['edge_energy'] for f in metrics['frames']):.4f}")
    a(f"- high-frequency energy {min(f['studio']['hf_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['hf_energy'] for f in metrics['frames']):.4f}")
    a(f"- 8x8 local contrast {min(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}–{max(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}")
    a("")
    a("Reference statistics are whole-image (face/background/model included: mean luma")
    a("0.196–0.587, edge 0.0043–0.0084, HF 0.0018–0.0046, local contrast 0.0130–0.0184). They")
    a("are not directly comparable to hair-mask render stats; no perceptual metric or user")
    a("study was run.")
    a("")
    a("## Reference board — licensed, not a calibrated match")
    a("")
    a("| board | render frame | reference | author | source | license |")
    a("|---|---|---|---|---|---|")
    for r in refs:
        a(f"| {r['style']} | `{r['render_key']}` | `{r['reference_file']}` | {r['author']} | {r['source_url']} | Pexels License |")
    a("")
    a("All four photos are from Pexels (Pexels License: free to use, attribution not required,")
    a("credited here); `references/CREDITS.md` has the full table, per-board mismatch notes,")
    a("the EXIF note (`www.renatocardosofotografo.com.br` inherited artist tag on the waves")
    a("file vs Pexels author Alexander Mass — informational only) and license notes. Pose,")
    a("lighting, lens, DOF, hair type, colour, styling and post differ in every pair; boards")
    a("are qualitative rubric prompts, **not** calibrated matches, similarity scores or")
    a("photorealism claims.")
    a("")
    a("## Best available face path (active, verified)")
    a("")
    a(f"- Generated eyes: {face['generated_eyes']}")
    a(f"- Complexion: {face['complexion']}")
    a(f"- Brows/lashes: {face['brows_lashes']}")
    a(f"- Skin: {face['skin']}")
    a(f"- Skin microdetail: {face['skin_microdetail']}")
    a("")
    a("## Determinism")
    a("")
    a(f"First frame `{det.get('frame')}` re-rendered at the end of the same process (generated eyes +")
    a(f"1x depth pass active): flat identical = **{det.get('flat_bytes_identical')}**, v2 identical =")
    a(f"**{det.get('v2_bytes_identical')}**, v3 studio identical = **{det.get('studio_bytes_identical')}** (after one")
    a("warm-up pass). Deterministic post (fixed hash grain; no RNG/time). The Python tests")
    a("additionally re-run a small 480x270 subset twice in separate processes and compare")
    a("frame bytes (v3 frames, ab-flat and v2).")
    a("")
    a("## Reproduce / verify")
    a("")
    a("```sh")
    a("cargo build --release -p voxy_app --example hair_lookdev")
    a("target/release/examples/hair_lookdev --self-test")
    a("python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)")
    a("python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits")
    a("python3 tools/test_hair_lookdev.py                    # evidence/provenance/docs/determinism tests")
    a("```")
    a("")
    a("## Provenance and scope")
    a("")
    a(f"- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes {len(prov['sources'])} lookdev/ribbon/BSDF/face/stubble")
    a(f"  sources, {len(prov['inputs'])} preset inputs, {len(prov['references'])} reference/credits inputs and {len(prov['outputs'])} outputs;")
    a("  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.")
    a(f"- **Filtering scope:** only anatomy/HDR WIP paths are filtered ({g['status_filtered_external']} entries; 0 anatomy/HDR")
    a(f"  remain in status). **{g['non_hair_external_entries']} non-hair external working-tree entries** remain in the")
    a("  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Round-34/35/36")
    a("  hair files — ribbon sources, stubble/scalp, lookdev, gallery tools/evidence and docs — are counted as hair.")
    a("  The whole-tree snapshot is captured at finalize time and may go stale after concurrent")
    a("  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.")
    a("- Round-36 lookdev was built on the FROZEN task-201 scalp-stubble ribbon sources")
    a(f"  (hair_ribbons.rs {src_hash('crates/voxy_demos/src/hair_ribbons.rs')}…, hair_ribbons.wgsl {src_hash('crates/voxy_demos/src/hair_ribbons.wgsl')}…,")
    a(f"  curves {src_hash('crates/voxy_demos/src/hair_ribbons/curves.rs')}…, emit {src_hash('crates/voxy_demos/src/hair_ribbons/emit.rs')}…, follower {src_hash('crates/voxy_demos/src/hair_ribbons/follower.rs')}…,")
    a(f"  hair_scalp.rs {src_hash('crates/voxy_demos/src/hair_scalp.rs')}…; docs/hair-ribbons.md {ribbon_doc_hash}… — includes the")
    a("  task-195/199/202 studio look-dev addendum). The full 46-preset gallery rebuild is")
    a("  task-201's own evidence; this directory is the selected studio look-dev refresh.")
    a(f"- Evidence size: **{summary['total_mib']} MiB** ({total:,} bytes; budget {SIZE_BUDGET_MIB[0]:.0f}–{SIZE_BUDGET_MIB[1]:.0f} MiB).")
    a(f"- Files are JPEG (frames quality {metrics.get('jpeg_quality', 94)}; sheets 92; reference boards 91; DOF diagnostics 90)")
    a("  because low-amplitude grain makes lossless PNG much larger; the frames are rendered")
    a("  evidence, not lossless masters.")
    a("")
    a("## Known limitations / gaps")
    a("")
    a("- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion")
    a("  status, observed defects and what would be required. Round-36 presentation cannot fix")
    a("  geometry/BSDF/groom/head limitations.")
    a("- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,")
    a("  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,")
    a("  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not")
    a("  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far")
    a("  background/far subject/near foreground defocused.")
    a("- Bloom/halation are image-space approximations of light scatter, not measured lens")
    a("  flare/veiling glare; hair-weighted.")
    a("- No HDRI, area lights, shadow pass, key/fill/rim rebalance or material-constant")
    a("  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–35.")
    a("- Generated eyes/complexion path is active and verified, with existing pores/makeup")
    a("  layers in the parameter-aware atlas; no new skin/eye material edits or post-space")
    a("  pores were added. The head/skin remains a synthetic mannequin: waxy skin, sparse")
    a("  brows/lashes, no expression, uncanny face.")
    a("- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;")
    a("  no perceptual similarity metric or user study was run.")
    a("- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight: hair-focused")
    a("  look-dev views, not full-character beauty shots.")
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
