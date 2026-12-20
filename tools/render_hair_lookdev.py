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
SIZE_BUDGET_MIB = (20.0, 35.0)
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
    per_preset = {}
    for preset in metrics["presets"]:
        rows = [f for f in frames if f["preset"] == preset]
        if not rows:
            continue
        per_preset[preset] = {
            "frames": len(rows),
            "hair_pixels_mean": round(average([r["hair_pixels"] for r in rows])),
            "studio_mean_luma": round(average([r["studio"]["mean_luma"] for r in rows]), 4),
            "studio_edge_energy": round(average([r["studio"]["edge_energy"] for r in rows]), 5),
            "studio_hf_energy": round(average([r["studio"]["hf_energy"] for r in rows]), 5),
            "studio_local_contrast_8x8": round(average([r["studio"]["local_contrast_8x8"] for r in rows]), 5),
        }
    total = tree_bytes(out)
    summary = {
        "schema": "voxy.hair.lookdev.summary.v1",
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
        "reference_boards": len(metrics["references"]),
        "total_bytes": total,
        "total_mib": round(total / 1048576, 2),
        "size_budget_mib": list(SIZE_BUDGET_MIB),
        "aggregate": {
            "studio_mean_luma": round(average([s["mean_luma"] for s in studio]), 4),
            "studio_edge_energy": round(average([s["edge_energy"] for s in studio]), 5),
            "studio_hf_energy": round(average([s["hf_energy"] for s in studio]), 5),
            "studio_local_contrast_8x8": round(average([s["local_contrast_8x8"] for s in studio]), 5),
            "ab_mean_luma_delta_pct": round(average([a["mean_luma_delta_pct"] for a in ab]), 3),
            "ab_edge_energy_ratio": round(average([a["edge_energy_ratio"] for a in ab]), 4),
            "ab_hf_energy_ratio": round(average([a["hf_energy_ratio"] for a in ab]), 4),
            "ab_note": "studio = same render + image-space backdrop gradient + gentle filmic tone + vignette + uniform 2/255 grain; no geometry/shading/detail added",
        },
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
            "note": "provenance sources/outputs/inputs are hashed against the current tree at finalize time; whole-tree git status/diff hashes also include non-hair external entries and are not hair-only",
        },
        "honesty": "docs/hair-photorealism.md; studio post does not change geometry/physics and is not photorealism evidence",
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
    # Outputs: every generated file under out except provenance/README/summary/references.
    old = {o["path"] for o in prov["outputs"]}
    files = evidence_files(out)
    paths = [Path(TOP) / name for name in sorted(files | old)]
    outputs = []
    for path in sorted(files):
        full = out / path
        outputs.append({"path": f"{TOP}/{path}", "bytes": full.stat().st_size, "sha256": sha256(full)})
    # README.md / summary.json are added by write_docs before this call.
    for extra in ("README.md", "summary.json"):
        full = out / extra
        if full.exists():
            outputs.append({"path": f"{TOP}/{extra}", "bytes": full.stat().st_size, "sha256": sha256(full)})
    prov["outputs"] = sorted(outputs, key=lambda o: o["path"])
    # Git snapshot (whole tree; anatomy/HDR filtered only).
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
        f"working-tree entries (other agents: gameplay/editor/audio/native_player/Unity/etc.) plus round-34 hair files "
        f"(ribbon/lookdev/gallery tools and docs are counted as hair); {filtered} anatomy/HDR entries filtered, "
        "0 anatomy/HDR remain. The whole-tree snapshot may be stale after concurrent edits — run "
        "tools/render_hair_lookdev.py --refresh-only to refresh; per-file sources/outputs hashes are authoritative "
        "for hair staleness.")
    prov["git"] = g
    if from_scope:
        g["filtered_scope"] = from_scope
    prov["hash_refresh_utc"] = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    prov["refresh_mode"] = "refresh_only (documentation edited after render; pixels/inputs unchanged)" if refresh_only else "full render"
    prov_path.write_text(json.dumps(prov, indent=1) + "\n")
    return prov


def selfcheck(out: Path, verbose: bool = True) -> tuple[bool, list[str], dict]:
    errors: list[str] = []
    prov = json.loads((out / "provenance.json").read_text())
    metrics = read_metrics(out)
    summary = json.loads((out / "summary.json").read_text())
    # 1) sources match current tree (lookdev is built on FROZEN task-196 sources)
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
            key = f"{p}-{v}"
            if not (out / "frames" / f"{key}.jpg").is_file():
                errors.append(f"missing frame {key}")
        for v in FLAT_VIEWS:
            if not (out / "ab-flat" / f"{p}-{v}.jpg").is_file():
                errors.append(f"missing flat A/B frame {p}-{v}")
    if not (out / "contact-sheet.jpg").is_file():
        errors.append("missing contact-sheet.jpg")
    if not (out / "ab-sheet.jpg").is_file():
        errors.append("missing ab-sheet.jpg")
    if len(metrics["references"]) != len(REFERENCES):
        errors.append(f"reference boards {len(metrics['references'])} != {len(REFERENCES)}")
    for style, _, _, _ in REFERENCES:
        if not (out / "reference-boards" / f"board-{style}.jpg").is_file():
            errors.append(f"missing reference board {style}")
    # 5) determinism + A/B sanity
    det = metrics.get("determinism") or {}
    if not (det.get("flat_bytes_identical") and det.get("studio_bytes_identical")):
        errors.append(f"determinism check failed: {det}")
    ab = [f["ab_flat"] for f in frames if "ab_flat" in f]
    if len(ab) != len(presets) * len(FLAT_VIEWS):
        errors.append(f"ab pairs {len(ab)} != {len(presets)*len(FLAT_VIEWS)}")
    for row in ab:
        if abs(row["mean_luma_delta_pct"]) > 25.0:
            errors.append(f"unexpected A/B luma shift {row['mean_luma_delta_pct']}")
        if not (0.7 <= row["edge_energy_ratio"] <= 1.4 and 0.7 <= row["hf_energy_ratio"] <= 1.6):
            errors.append(f"post unexpectedly changes detail energies: edge={row['edge_energy_ratio']} hf={row['hf_energy_ratio']}")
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
    refs = metrics["references"]
    lines = []
    a = lines.append
    a("# Hair studio look-dev closeups + honest reference board (task-195, round 34)")
    a("")
    a("> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**")
    a("> These images are an artist-directed hair-shader look-dev exercise. They are not a")
    a("> photoreal human-hair result, there is no photograph-reference validation, and the")
    a("> studio backdrop/tone/vignette/grain is image-space presentation only: it does not")
    a("> change hair geometry, shading, AO/self-shadow or physics and adds no detail.")
    a("> The acceptance rubric, per-criterion status and observed defects are in")
    a("> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).")
    a("")
    a("## What is here")
    a("")
    a(f"- `frames/<preset>-<view>.jpg` — {summary['frames']} studio frames, 1920x1080, 4x MSAA,")
    a(f"  JPEG quality {metrics.get('jpeg_quality', 93)}, rendered offscreen on Metal with the frozen ribbon path")
    a("  (`mesh_with_hair_ribbons` + `female_hair::ribbon_shader`) and hair BSDF.")
    a(f"- `contact-sheet.jpg` — {len(summary['presets'])} presets x {len(summary['views'])} views grid.")
    a(f"- `ab-flat/<preset>-<view>.jpg` — {summary['ab_flat_pairs']} untouched flat-grey baseline renders")
    a("  (clear 0.11/0.12/0.14 linear, no post) for the same presets in `back` and `closeup`.")
    a("- `ab-sheet.jpg` — flat vs studio pairs side by side (back, closeup).")
    a("- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards")
    a("  (render left, licensed Pexels photograph right, mismatch note printed).")
    a("- `references/` — the four downloaded Pexels JPEGs + `CREDITS.md` (author, URL,")
    a("  license, per-board mismatch notes). Third-party reference inputs, not Voxy output.")
    a("- `metrics.json` — per-frame cameras, hair-mask statistics, flat/studio A/B, whole-frame")
    a("  statistics, reference image statistics, determinism check, post parameters.")
    a("- `summary.json`, `provenance.json` — aggregates and SHA-256 provenance manifest.")
    a("- `README.md` — this file.")
    a("")
    a("## Presets and views")
    a("")
    a("Presets: " + ", ".join(f"`{p}`" for p in summary["presets"]) + ".")
    a("")
    a("| view | framing | body/head in frame |")
    a("|---|---|---|")
    a("| `back` | full hair from behind, hair-only studio frame | no (hair only) |")
    a("| `side` | tight profile head/hair close-up | yes (head, no torso) |")
    a("| `crown` | high-angle crown/hairline/parting close-up | yes (head top/forehead) |")
    a("| `detail` | close 3/4-back on the braid/ponytail/lower hair | no (hair only) |")
    a("| `closeup` | 3/4 front head/hair close-up | yes (head/neck) |")
    a("")
    a("`back` and `detail` are rendered **hair-only** (the mannequin body/head is hidden)")
    a("so the frame is about the hair, not the naked mannequin; `side`, `crown` and")
    a("`closeup` include the head so the hairline, face, skin and eye limitations are")
    a("visible honestly. No full-body framing is used. Cameras are fitted from the")
    a("rest-pose guide positions (see `metrics.json` `camera` entries).")
    a("")
    a("## Studio presentation and A/B vs flat grey")
    a("")
    a("The flat-grey baseline is the untouched render. The studio version applies, in")
    a("image space only: (1) a procedural warm charcoal backdrop gradient with an overhead")
    a("studio pool and a subtle cool floor rim, composited through a soft coverage mask")
    a("derived from distance to the flat clear colour; (2) a gentle linear-light filmic")
    pp = metrics["post"]["params"]
    a(f"tone/contrast/saturation curve (exposure {pp['exposure']:.2f}, contrast {pp['contrast']:.2f} around 0.18, saturation")
    a(f"{pp['saturation']:.2f}, soft shoulder {pp['shoulder']:.2f}, warm balance {pp['balance'][0]:.2f}/{pp['balance'][1]:.2f}/{pp['balance'][2]:.3f}); (3) a soft vignette ({pp['vignette']:.2f});")
    a(f"(4) deterministic uniform low-amplitude grain ({pp['grain_amplitude_8bit']:.1f}/255, splitmix-style hash of x,y,seed {pp['grain_seed']}).")
    a("There is **no** sharpening, cloning, texture synthesis, AI upscaling, added strands or")
    a("depth-of-field blur (the backdrop is already a smooth synthetic gradient; subject-side")
    a("defocus was not applied).")
    a("")
    a(f"Aggregate A/B over the {summary['ab_flat_pairs']} flat/studio pairs (hair mask):")
    a("")
    a(f"- mean hair-mask luma shift: **{agg['ab_mean_luma_delta_pct']:+.2f}%**")
    a(f"- edge-energy ratio studio/flat: **{agg['ab_edge_energy_ratio']:.3f}**")
    a(f"- high-frequency-energy ratio studio/flat: **{agg['ab_hf_energy_ratio']:.3f}**")
    a("")
    a("The ratios stay close to 1 because the post is a global tone/vignette/light grain")
    a("treatment; it does not create hair structure. Per-pair values are in `metrics.json`.")
    a("")
    a("Whole-frame hair-mask diagnostics range over the studio frames:")
    a("")
    a(f"- mean luma {min(f['studio']['mean_luma'] for f in metrics['frames']):.3f}–{max(f['studio']['mean_luma'] for f in metrics['frames']):.3f}"
      f" (0..1, Rec.709 display-referred)")
    a(f"- edge energy {min(f['studio']['edge_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['edge_energy'] for f in metrics['frames']):.4f}")
    a(f"- high-frequency energy {min(f['studio']['hf_energy'] for f in metrics['frames']):.4f}–{max(f['studio']['hf_energy'] for f in metrics['frames']):.4f}")
    a(f"- 8x8 local contrast {min(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}–{max(f['studio']['local_contrast_8x8'] for f in metrics['frames']):.4f}")
    a("")
    a("These are descriptive image statistics, not perceptual scores and not evidence of")
    a("photorealism. The hair mask comes from a hair-only render vs the flat clear colour;")
    a("reference statistics are whole-image (face/background/model included) and are not")
    a("directly comparable.")
    a("")
    a("## Reference board — licensed, not a calibrated match")
    a("")
    a("| board | render frame | reference | author | source | license |")
    a("|---|---|---|---|---|---|")
    for r in refs:
        a(f"| {r['style']} | `{r['render_key']}` | `{r['reference_file']}` | {r['author']} | {r['source_url']} | Pexels License |")
    a("")
    a("All four photographs are from Pexels (Pexels License: free to use, attribution not")
    a("required, credited here); see `references/CREDITS.md` for the full table and the")
    a("per-board mismatch notes. Pose, lighting, lens, depth of field, hair type, colour,")
    a("styling and post-processing differ from the renders; the boards are qualitative")
    a("rubric prompts, **not** a calibrated match, similarity score or photorealism claim.")
    a("")
    a("## Determinism")
    a("")
    a(f"First frame `{det.get('frame')}` re-rendered at the end of the same process: flat bytes")
    a(f"identical = **{det.get('flat_bytes_identical')}**, studio bytes identical = **{det.get('studio_bytes_identical')}**")
    a("(after one warm-up pass). Deterministic post (fixed hash grain; no RNG/time).")
    a("The Python tests additionally re-run a small 480x270 subset twice in separate")
    a("processes and compare frame bytes.")
    a("")
    a("## Reproduce / verify")
    a("")
    a("```sh")
    a("cargo build --release -p voxy_app --example hair_lookdev")
    a("target/release/examples/hair_lookdev --self-test")
    a("python3 tools/render_hair_lookdev.py            # full evidence run (sips needed for refs)")
    a("python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits")
    a("python3 tools/test_hair_lookdev.py              # evidence/provenance/docs tests")
    a("```")
    a("")
    a("## Provenance and scope")
    a("")
    a(f"- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes {len(prov['sources'])} lookdev/ribbon/BSDF sources,")
    a(f"  {len(prov['inputs'])} preset inputs, {len(prov['references'])} reference/credits inputs and {len(prov['outputs'])} outputs;")
    a("  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.")
    a(f"- **Filtering scope:** only anatomy/HDR WIP paths are filtered ({g['status_filtered_external']} entries; 0 anatomy/HDR")
    a(f"  remain in status). **{g['non_hair_external_entries']} non-hair external working-tree entries** remain in the")
    a("  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair staleness")
    a("  is checked from the per-file `sources`/`outputs` hashes.")
    def src_hash(path: str) -> str:
        for src in prov["sources"]:
            if src["path"] == path:
                return src["sha256"][:8]
        return "?"
    ribbon_doc_hash = sha256(ROOT / "docs/hair-ribbons.md")[:8]
    a("- Round-34 lookdev was built on the FROZEN task-196 ribbon sources (hair_ribbons.rs")
    a(f"  {src_hash('crates/voxy_demos/src/hair_ribbons.rs')}…, hair_ribbons.wgsl {src_hash('crates/voxy_demos/src/hair_ribbons.wgsl')}…, curves {src_hash('crates/voxy_demos/src/hair_ribbons/curves.rs')}…, emit {src_hash('crates/voxy_demos/src/hair_ribbons/emit.rs')}…, follower {src_hash('crates/voxy_demos/src/hair_ribbons/follower.rs')}…;")
    a(f"  docs/hair-ribbons.md {ribbon_doc_hash}… — includes the task-195 studio look-dev addendum appended after task-196 completion).")
    a("  The full 46-preset gallery rebuild is task-196's own evidence; this directory is the")
    a("  selected studio look-dev refresh.")
    a(f"- Evidence size: **{summary['total_mib']} MiB** ({summary['total_bytes']:,} bytes; budget {SIZE_BUDGET_MIB[0]:.0f}–{SIZE_BUDGET_MIB[1]:.0f} MiB).")
    a("- Files are JPEG (frames quality 93; sheets 92; reference boards 91) because low-amplitude")
    a("  grain makes lossless PNG much larger; the frames are the rendered evidence, not lossless masters.")
    a("")
    a("## Known limitations / gaps")
    a("")
    a("- Not photorealistic; see `docs/hair-photorealism.md` for the criterion-by-criterion")
    a("  status and the concrete observed defects (root cap/hairline, flyaway density, curl")
    a("  structure, skin/eyes, lighting/depth, reference mismatch).")
    a("- Studio backdrop/tone is presentation only; it cannot fix geometry/BSDF limitations.")
    a("- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;")
    a("  no perceptual similarity metric or user study was run.")
    a("- Depth-of-field/background blur is not implemented (optional in the brief); no")
    a("  synthetic bokeh/bloom/sharpening was added.")
    a("- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight, so these")
    a("  are hair-focused look-dev views, not full-character beauty shots.")
    a("")
    (out / "README.md").write_text("\n".join(lines).rstrip("\n") + "\n")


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
