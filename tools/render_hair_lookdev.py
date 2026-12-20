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
SIZE_BUDGET_MIB = (20.0, 30.0)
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
    v1v2 = [f["v2_vs_v1"] for f in frames if "v2_vs_v1" in f]
    v1frames = [f["v1"] for f in frames if "v1" in f]
    portrait = [f["portrait_stats"] for f in frames]
    per_preset = {}
    for preset in metrics["presets"]:
        rows = [f for f in frames if f["preset"] == preset]
        if not rows:
            continue
        h1 = [f["v2_vs_v1"]["hair"]["mean_luma_delta_pct"] for f in rows if "v2_vs_v1" in f]
        per_preset[preset] = {
            "frames": len(rows),
            "hair_pixels_mean": round(average([r["hair_pixels"] for r in rows])),
            "studio_mean_luma": round(average([r["studio"]["mean_luma"] for r in rows]), 4),
            "studio_edge_energy": round(average([r["studio"]["edge_energy"] for r in rows]), 5),
            "studio_hf_energy": round(average([r["studio"]["hf_energy"] for r in rows]), 5),
            "studio_local_contrast_8x8": round(average([r["studio"]["local_contrast_8x8"] for r in rows]), 5),
            "v2_vs_v1_hair_luma_delta_pct_mean": round(average(h1), 3) if h1 else None,
        }
    total = tree_bytes(out)
    summary = {
        "schema": "voxy.hair.lookdev.summary.v2",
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
        "v1_frames": len(v1frames),
        "v1_v2_pairs": len(v1v2),
        "reference_boards": len(metrics["references"]),
        "total_bytes": total,
        "total_mib": round(total / 1048576, 2),
        "size_budget_mib": list(SIZE_BUDGET_MIB),
        "post_versions": {
            "flat_grey": "untouched render; clear (0.11,0.12,0.14) linear; no post",
            "v1_round34": "round-34 studio post (saved in v1/ for the 20 flat views + v1-v2-sheet.jpg only)",
            "v2_round35": "current frames/ = portrait post: background-only DOF blur + hair-weighted linear bloom/halation + new procedural backdrop (pool/floor/bokeh discs) + refined filmic tone + vignette + grain",
        },
        "aggregate": {
            "studio_mean_luma": round(average([s["mean_luma"] for s in studio]), 4),
            "studio_edge_energy": round(average([s["edge_energy"] for s in studio]), 5),
            "studio_hf_energy": round(average([s["hf_energy"] for s in studio]), 5),
            "studio_local_contrast_8x8": round(average([s["local_contrast_8x8"] for s in studio]), 5),
            "ab_mean_luma_delta_pct": round(average([a["mean_luma_delta_pct"] for a in ab]), 3),
            "ab_edge_energy_ratio": round(average([a["edge_energy_ratio"] for a in ab]), 4),
            "ab_hf_energy_ratio": round(average([a["hf_energy_ratio"] for a in ab]), 4),
            "ab_note": "flat -> v2 portrait post on the hair mask; v2 = same render + image-space poster; no geometry/shading/detail added",
            "v1_v2_hair_mean_luma_delta_pct": round(average([v["hair"]["mean_luma_delta_pct"] for v in v1v2]), 4),
            "v1_v2_hair_edge_energy_ratio": round(average([v["hair"]["edge_energy_ratio"] for v in v1v2]), 4),
            "v1_v2_hair_hf_energy_ratio": round(average([v["hair"]["hf_energy_ratio"] for v in v1v2]), 4),
            "v1_v2_background_mean_abs_diff_8bit": round(average([v["background"]["mean_abs_diff_8bit"] for v in v1v2]), 3),
            "v1_v2_background_edge_energy_ratio": round(average([v["background"]["edge_energy_ratio"] for v in v1v2]), 4),
            "v1_v2_background_hf_energy_ratio": round(average([v["background"]["hf_energy_ratio"] for v in v1v2]), 4),
            "v1_mean_luma": round(average([s["mean_luma"] for s in v1frames]), 4),
            "v1_edge_energy": round(average([s["edge_energy"] for s in v1frames]), 5),
            "v1_hf_energy": round(average([s["hf_energy"] for s in v1frames]), 5),
            "v1_v2_note": "v1 -> v2 over the 20 flat views: hair-mask edge/hf ratios stay near 1 (DOF never filters subject pixels; only tone/bloom change), while background pixels get the new blurred backdrop/floor/bokeh discs (mean abs diff > 0)",
            "bloom_highlight_pixels_sum": sum(int(p["highlight_pixels"]) for p in portrait),
            "bloom_highlight_pixels_frames_with_any": sum(1 for p in portrait if p["highlight_pixels"] > 0),
            "bloom_added_mean_8bit_mean": round(average([p["bloom_added_mean_8bit"] for p in portrait]), 4),
            "bloom_added_max_8bit_max": round(max(p["bloom_added_max_8bit"] for p in portrait), 3),
        },
        "dof_proof": metrics["post"]["dof_proof"],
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
        "honesty": "docs/hair-photorealism.md; studio v2 post does not change geometry/physics and is not photorealism evidence",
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
                   "crates/voxy_demos/src/female_scene/", "crates/voxy_demos/src/female_demo/presentation.rs",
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
    # 1) sources match current tree (lookdev built on FROZEN task-198 ribbons)
    stale = [s["path"] for s in prov["sources"] if not (ROOT / s["path"]).exists() or sha256(ROOT / s["path"]) != s["sha256"]]
    if stale:
        errors.append(f"sources stale vs current tree: {stale}")
    # 2) outputs listed == files on disk (except provenance/references) and hashes match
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
    # 3) inputs & references
    for i in prov["inputs"]:
        p = ROOT / i["path"]
        if not p.exists() or sha256(p) != i["sha256"]:
            errors.append(f"preset input stale {i['path']}")
    for r in prov["references"]:
        p = ROOT / r["path"]
        if not p.exists() or sha256(p) != r["sha256"]:
            errors.append(f"reference input stale {r['path']}")
    # 4) counts & structure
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
            if not (out / "v1" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing round-34 v1 frame {p}-{v}")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v1-v2-sheet.jpg"):
        if not (out / sheet).is_file():
            errors.append(f"missing {sheet}")
    if len(metrics["references"]) != len(REFERENCES):
        errors.append(f"reference boards {len(metrics['references'])} != {len(REFERENCES)}")
    for style, _, _, _ in REFERENCES:
        if not (out / "reference-boards" / f"board-{style}.jpg").is_file():
            errors.append(f"missing reference board {style}")
    # 5) determinism + A/B + v1->v2 sanity
    det = metrics.get("determinism") or {}
    for key in ("flat_bytes_identical", "v1_bytes_identical", "studio_bytes_identical"):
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
    v1v2 = [f["v2_vs_v1"] for f in frames if "v2_vs_v1" in f]
    if len(v1v2) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"v1->v2 pairs {len(v1v2)} != {len(presets)*len(FLAT_VIEWS)}")
    for v in v1v2:
        h = v["hair"]
        if abs(h["mean_luma_delta_pct"]) > 15.0:
            errors.append(f"v1->v2 hair luma shift too large: {h['mean_luma_delta_pct']}")
        if not (0.85 <= h["edge_energy_ratio"] <= 1.35 and 0.85 <= h["hf_energy_ratio"] <= 1.35):
            errors.append(f"DOF/bloom changed hair detail too much: edge={h['edge_energy_ratio']} hf={h['hf_energy_ratio']}")
        if v["background"]["mean_abs_diff_8bit"] <= 0.5:
            errors.append("new backdrop did not change background pixels")
    dof = metrics["post"].get("dof_proof", {})
    if dof.get("subject_blur_sigma_px") != 0.0:
        errors.append("DOF subject blur must be 0")
    if not (0.05 <= dof.get("hf_energy_ratio", 1.0) <= 0.9):
        errors.append(f"DOF proof did not show background HF reduction: {dof.get('hf_energy_ratio')}")
    if dof.get("sharp_backdrop", {}).get("hf_energy", 0.0) <= 0.0:
        errors.append("DOF proof sharp backdrop has no HF energy")
    # bloom: present on at least some frames, bounded, deterministic stats present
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
    # 6) scope fields & honesty
    g = prov["git"]
    if g.get("status_filtered_external", 0) <= 0 or "anatomy" not in g.get("filtered_scope", ""):
        errors.append("missing anatomy/HDR filtered scope")
    if "non_hair_external_entries" not in g:
        errors.append("missing non_hair_external_entries")
    if any(("photoreal-anatomy" in line or "hotel_room" in line or "lythwood" in line) for line in g.get("status", [])):
        errors.append("anatomy/HDR entry leaked into status")
    if "NOT photorealistic" not in prov.get("status_callout", "") and "NOT photorealistic" not in metrics.get("status", ""):
        errors.append("missing honest status callout")
    # 7) size budget
    total = tree_bytes(out)
    mib = total / 1048576
    if not (SIZE_BUDGET_MIB[0] <= mib <= SIZE_BUDGET_MIB[1]):
        errors.append(f"evidence size {mib:.2f} MiB outside {SIZE_BUDGET_MIB}")
    if summary.get("total_bytes") != total:
        errors.append("summary total_bytes stale")
    # 8) docs presence / no unresolved tokens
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
        "v1_frames": len([f for f in frames if "v1" in f]),
        "v1_v2_pairs": len(v1v2),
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
    dof = post["dof_proof"]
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
    a("# Hair studio portrait look-dev v2 + honest reference board (task-199, round 35)")
    a("")
    a("> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**")
    a("> These images are an artist-directed hair-shader look-dev exercise, not a photoreal")
    a("> human-hair result; there is no photograph-reference validation and no perceptual")
    a("> score. Round-35 adds **image-space** portrait presentation only (background-only")
    a("> DOF blur, hair-weighted linear bloom/halation, a new procedural backdrop, refined")
    a("> filmic tone/vignette/grain). It does not change hair geometry, BSDF, lighting,")
    a("> AO/self-shadow or physics and adds no hair detail. Acceptance rubric and")
    a("> per-criterion status: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).")
    a("")
    a("## What is new in v2 (round 35)")
    a("")
    a("- **Background-only portrait DOF**: the new procedural backdrop (warm key pool,")
    a("  cool rim falloff, soft floor/horizon, out-of-focus studio practical discs) is")
    a("  Gaussian-blurred (sigma 7 px at 1920x1080) as a *background layer only*, then")
    a("  bilinearly upsampled. Subject/hair pixels are **never** spatially filtered —")
    a("  the flat-grey coverage mask composites the sharp subject over the blurred")
    a("  background. The renderer depth buffer is not read back, so there is no")
    a("  subject-side DOF/bokeh (no fake blur of hair detail).")
    a(f"  DOF proof (same backdrop layer, sharp vs blurred): HF energy ratio **{dof['hf_energy_ratio']:.3f}**")
    a(f"  (sharp {dof['sharp_backdrop']['hf_energy']:.6f} → blurred {dof['blurred_backdrop']['hf_energy']:.6f}),")
    a(f"  edge ratio {dof['edge_energy_ratio']:.3f} (gradient-dominated); subject blur sigma = 0.0.")
    a("- **Bloom + halation** (linear light, hair-weighted): hair-partition highlights feed a")
    a(f"  soft-knee threshold at {pp['bloom_threshold']:.2f} linear (knee {pp['bloom_knee']:.2f}, sigma {pp['bloom_sigma']:.1f} px,")
    a(f"  strength {pp['bloom_strength']:.2f}); non-hair subject highlights (skin/eyes) use the higher")
    a(f"  {pp['off_hair_bloom_threshold']:.2f} threshold so the face does not wash out. A wider warm")
    a(f"  halation blur (sigma {pp['halation_sigma']:.1f} px, threshold {pp['halation_threshold']:.2f}, tint")
    a(f"  {pp['halation_tint'][0]:.2f}/{pp['halation_tint'][1]:.2f}/{pp['halation_tint'][2]:.2f}, strength {pp['halation_strength']:.2f}) is added.")
    a(f"  Both are additive and bounded per channel by `max_added` = {pp['max_added']:.2f} linear, then the filmic")
    a("  shoulder/clamp. They cannot add strands or real detail.")
    a("- **Improved studio backdrop**: warm-to-cool vertical gradient, overhead warm key pool,")
    a("  cool lower-right rim, soft floor band + reflected floor pool, seven sharp-edged")
    a("  studio practical discs that become bokeh after the background blur.")
    a(f"- **Refined filmic tone/vignette/grain**: exposure {pp['exposure']:.2f}, contrast {pp['contrast']:.2f} around")
    a(f"  0.18, saturation {pp['saturation']:.2f}, shoulder {pp['shoulder']:.2f}, warm balance")
    a(f"  {pp['balance'][0]:.2f}/{pp['balance'][1]:.2f}/{pp['balance'][2]:.3f}, vignette {pp['vignette']:.2f}, deterministic uniform")
    a(f"  grain {pp['grain_amplitude_8bit']:.1f}/255 (seed {pp['grain_seed']}).")
    a("- **Before/after**: round-34 studio post (v1) is reproduced unchanged and applied to")
    a("  the **current** flat render (with generated eyes + task-198 ribbons) for the 20")
    a("  flat views (`v1/`), then compared in `v1-v2-sheet.jpg` and `v2_vs_v1` metrics; the")
    a("  same untouched flat render is the baseline for both (`ab-flat/`, `ab-sheet.jpg`).")
    a("  `v1-v2` therefore isolates the post change only. The actual round-34 evidence")
    a("  (committed in the round-34 review) used legacy globe eyes and task-196 ribbons;")
    a("  round-34 lookdev did NOT have generated eyes — only round-35 does.")
    a("- **Best available face path active**: generated eyes (`FemaleEyeSurface`, generated")
    a("  meshes + sclera/iris mip textures, directional studio reflections, OFFLINE")
    a("  occlusion trace, legacy eye globes removed), parameter-aware complexion atlas")
    a("  (`atlas_for_parameters`), brows/lashes from FaceFeatures (already in the ribbon")
    a("  mesh). Round-34 lookdev used legacy globe material + static atlas; v2 wires the")
    a("  generated eyes + parameter-aware atlas into `hair_lookdev` (see `best_face_path`).")
    a("- **Lighting/BSDF unchanged**: no HDRI, area lights, shadows, key/fill/rim")
    a("  rebalance or material-constant change — this task is image-space presentation")
    a("  only; the default gallery and renderer are untouched.")
    a("")
    a("## What is here")
    a("")
    a(f"- `frames/<preset>-<view>.jpg` — {summary['frames']} **v2** studio frames, 1920x1080, 4x MSAA,")
    a("  JPEG quality 93, offscreen Metal with the frozen ribbon path and hair BSDF.")
    a(f"- `contact-sheet.jpg` — {len(summary['presets'])} presets x {len(summary['views'])} views grid (v2).")
    a(f"- `ab-flat/<preset>-<view>.jpg` — {summary['ab_flat_pairs']} untouched flat-grey baseline renders.")
    a("- `ab-sheet.jpg` — flat vs v2 studio pairs (back, closeup).")
    a(f"- `v1/<preset>-<view>.jpg` — {summary['v1_frames']} round-34 studio-post frames (same flat render).")
    a("- `v1-v2-sheet.jpg` — round-34 v1 vs round-35 v2 pairs (back, closeup).")
    a("- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards")
    a("  (v2 render left, licensed Pexels photograph right, mismatch note printed).")
    a("- `references/` — the four Pexels JPEGs + `CREDITS.md` (authors, URLs, license,")
    a("  EXIF note for the waves photo, per-board mismatch notes).")
    a("- `metrics.json` — cameras, hair-mask stats, flat→v2 A/B, v1→v2 hair/background")
    a("  comparisons, DOF proof, bloom/halation stats, whole-frame/reference stats,")
    a("  determinism, post params, best-face-path record.")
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
    a("`back` and `detail` are hair-only (the mannequin body/head is hidden) so the frame")
    a("is about the hair; `side`, `crown` and `closeup` include the head (and generated")
    a("eyes) so hairline, face, skin and eye limitations are visible honestly. No")
    a("full-body framing is used. Cameras are fitted from rest-pose guide positions.")
    a("")
    a("## Image-space pipeline (exact scope)")
    a("")
    a("Input = untouched flat-grey render (clear 0.11/0.12/0.14 linear). Order:")
    a("1. linear-light exposure/balance; hair-weighted highlight maps (bloom scalar/colour,")
    a("   halation scalar) at half resolution; Gaussian blur (bloom sigma 5, halation 12);")
    a("   additive bounded glow added to the subject's linear light;")
    a("2. refined filmic tone/contrast/saturation/shoulder; sRGB encode;")
    a("3. composite over the blurred procedural studio backdrop using the soft flat-grey")
    a("   coverage mask (anti-aliased edges blend);")
    a("4. soft lens vignette and deterministic uniform grain over the whole frame.")
    a("")
    a("No sharpening, cloning, texture synthesis, AI upscaling, added strands/hair detail,")
    a("depth-buffer readback, subject-side DOF, HDRI, area lights, shadow pass, or geometry/")
    a("shading change. The render/lighting rig is identical to round 34.")
    a("")
    a("## A/B results (hair mask; descriptive, not perceptual scores)")
    a("")
    a(f"- **flat → v2** over the {summary['ab_flat_pairs']} pairs: mean hair-mask luma shift")
    a(f"  **{agg['ab_mean_luma_delta_pct']:+.2f}%** (range {min(f['ab_flat']['mean_luma_delta_pct'] for f in metrics['frames'] if 'ab_flat' in f):+.2f}%..{max(f['ab_flat']['mean_luma_delta_pct'] for f in metrics['frames'] if 'ab_flat' in f):+.2f}%), edge-energy ratio")
    a(f"  **{agg['ab_edge_energy_ratio']:.3f}**, high-frequency-energy ratio **{agg['ab_hf_energy_ratio']:.3f}**")
    a("  (uniform grain + subtle bloom; no sharpening or added structure).")
    a(f"- **v1 → v2** over the same pairs: hair-mask mean-luma change **{agg['v1_v2_hair_mean_luma_delta_pct']:+.2f}%**,")
    a(f"  hair edge ratio **{agg['v1_v2_hair_edge_energy_ratio']:.3f}**, hair HF ratio **{agg['v1_v2_hair_hf_energy_ratio']:.3f}**")
    a("  → hair detail is preserved (DOF never filters subject pixels). Background pixels")
    a(f"  change (mean abs diff **{agg['v1_v2_background_mean_abs_diff_8bit']:.2f}**/255; new blurred backdrop,")
    a(f"  edge ratio {agg['v1_v2_background_edge_energy_ratio']:.3f}, HF ratio {agg['v1_v2_background_hf_energy_ratio']:.3f}).")
    a(f"- **Bloom/halation**: {agg['bloom_highlight_pixels_frames_with_any']}/{summary['frames']} frames have highlight pixels")
    a(f"  above threshold (sum {agg['bloom_highlight_pixels_sum']}); mean added {agg['bloom_added_mean_8bit_mean']:.2f}/255,")
    a(f"  maximum added {agg['bloom_added_max_8bit_max']:.1f}/255 (bounded by max_added).")
    a("")
    a("Hair-mask diagnostics over the 50 v2 frames (Rec.709, 0..1):")
    a("")
    a(f"- mean luma {min(f['studio']['mean_luma'] for f in metrics['frames']):.3f}–{max(f['studio']['mean_luma'] for f in metrics['frames']):.3f}")
    a(f"- edge energy {min(f['studio']['edge_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['edge_energy'] for f in metrics['frames']):.4f}")
    a(f"- high-frequency energy {min(f['studio']['hf_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['hf_energy'] for f in metrics['frames']):.4f}")
    a(f"- 8x8 local contrast {min(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}–{max(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}")
    a("")
    a("Reference statistics are whole-image (face/background/model included: mean luma")
    a("0.196–0.587, edge 0.0043–0.0084, HF 0.0018–0.0046, local contrast 0.0130–0.0184).")
    a("They are not directly comparable to hair-mask render stats and no perceptual")
    a("metric or user study was run.")
    a("")
    a("## Reference board — licensed, not a calibrated match")
    a("")
    a("| board | render frame | reference | author | source | license |")
    a("|---|---|---|---|---|---|")
    for r in refs:
        a(f"| {r['style']} | `{r['render_key']}` | `{r['reference_file']}` | {r['author']} | {r['source_url']} | Pexels License |")
    a("")
    a("All four photos are from Pexels (Pexels License: free to use, attribution not")
    a("required, credited here); `references/CREDITS.md` has the full table, per-board")
    a("mismatch notes, the EXIF note (`www.renatocardosofotografo.com.br` inherited artist")
    a("tag on the waves file vs Pexels author Alexander Mass — informational only) and")
    a("license notes. Pose, lighting, lens, DOF, hair type, colour, styling and post")
    a("differ in every pair; the boards are qualitative rubric prompts, **not** a")
    a("calibrated match, similarity score or photorealism claim.")
    a("")
    a("## Best available face path (active)")
    a("")
    a(f"- Generated eyes: {face['generated_eyes']}")
    a(f"- Complexion: {face['complexion']}")
    a(f"- Brows/lashes: {face['brows_lashes']}")
    a(f"- Skin: {face['skin']}")
    a("")
    a("## Determinism")
    a("")
    a(f"First frame `{det.get('frame')}` re-rendered at the end of the same process (with generated")
    a(f"eyes active): flat identical = **{det.get('flat_bytes_identical')}**, v1 identical = **{det.get('v1_bytes_identical')}**,")
    a(f"v2 studio identical = **{det.get('studio_bytes_identical')}** (after one warm-up pass).")
    a("Deterministic post (fixed hash grain; no RNG/time). The Python tests additionally")
    a("re-run a small 480x270 subset twice in separate processes and compare frame bytes")
    a("(frames, ab-flat and v1).")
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
    a(f"- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes {len(prov['sources'])} lookdev/ribbon/BSDF/face")
    a(f"  sources, {len(prov['inputs'])} preset inputs, {len(prov['references'])} reference/credits inputs and {len(prov['outputs'])} outputs;")
    a("  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.")
    a(f"- **Filtering scope:** only anatomy/HDR WIP paths are filtered ({g['status_filtered_external']} entries; 0 anatomy/HDR")
    a(f"  remain in status). **{g['non_hair_external_entries']} non-hair external working-tree entries** remain in the")
    a("  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Round-34/35")
    a("  hair files — ribbon sources, lookdev, gallery tools/evidence and docs — are counted as hair.")
    a("  The whole-tree snapshot is captured at finalize time and may go stale after concurrent")
    a("  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.")
    a("- Round-35 lookdev was built on the FROZEN task-198 ribbon sources")
    a(f"  (hair_ribbons.rs {src_hash('crates/voxy_demos/src/hair_ribbons.rs')}…, hair_ribbons.wgsl {src_hash('crates/voxy_demos/src/hair_ribbons.wgsl')}…,")
    a(f"  curves {src_hash('crates/voxy_demos/src/hair_ribbons/curves.rs')}…, emit {src_hash('crates/voxy_demos/src/hair_ribbons/emit.rs')}…, follower {src_hash('crates/voxy_demos/src/hair_ribbons/follower.rs')}…;")
    a(f"  docs/hair-ribbons.md {ribbon_doc_hash}… — includes the task-195/199 studio look-dev addendum).")
    a("  The full 46-preset gallery rebuild is task-198's own evidence; this directory is the")
    a("  selected studio look-dev refresh.")
    a(f"- Evidence size: **{summary['total_mib']} MiB** ({total:,} bytes; budget {SIZE_BUDGET_MIB[0]:.0f}–{SIZE_BUDGET_MIB[1]:.0f} MiB).")
    a("- Files are JPEG (frames quality 93; sheets 92; reference boards 91) because low-amplitude")
    a("  grain makes lossless PNG much larger; the frames are rendered evidence, not lossless masters.")
    a("")
    a("## Known limitations / gaps")
    a("")
    a("- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion")
    a("  status, observed defects and what would be required. Round-35 post is presentation")
    a("  only and cannot fix geometry/BSDF/groom/head limitations.")
    a("- DOF is background-layer only: no depth-buffer readback, no subject-side defocus/")
    a("  bokeh, no foreground blur; hair/face pixels are not spatially filtered.")
    a("- Bloom/halation are image-space approximations of light scatter, not measured lens")
    a("  flare/veiling glare; they are hair-weighted (lower threshold on hair than skin/eyes).")
    a("- No HDRI, area lights, shadow pass, key/fill/rim rebalance or material-constant")
    a("  change in this task; lighting rig is the same fixed analytic key/rim/sky as round 34.")
    a("- Generated eyes/complexion path is active (see above), but the head/skin remains a")
    a("  synthetic mannequin: waxy skin, sparse brows/lashes, no expression, uncanny face.")
    a("- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;")
    a("  no perceptual similarity metric or user study was run.")
    a("- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight, so these are")
    a("  hair-focused look-dev views, not full-character beauty shots.")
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
