#!/usr/bin/env python3
"""Evidence, docs and determinism tests for the hair studio look-dev (task-195).

Standard library only. Run after `tools/render_hair_lookdev.py`:

    python3 tools/test_hair_lookdev.py
    python3 tools/test_hair_lookdev.py --skip-rerun   # skip the 480x270 rerun

Checks: Rust self-test; provenance hashes/outputs/scope/size; 10 presets x 5
views + flat A/B pairs + reference boards/credits; metrics sanity (A/B does not
add structure, hair-only/head views classified); determinism by re-running a
small subset twice in separate processes; docs honesty/rubric/reference links.
"""
from __future__ import annotations

import argparse
import json
import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import render_hair_lookdev as rl  # noqa: E402

REQUIRED_RUBRIC = [
    "strand detail",
    "hairline",
    "flyaways",
    "translucency",
    "colour/material",
    "head/skin/eyes",
    "composition/lighting",
    "reference match",
]
FAILURES: list[str] = []
CHECKS = 0


def check(condition: bool, message: str) -> None:
    global CHECKS
    CHECKS += 1
    status = "ok" if condition else "FAIL"
    print(f"  [{status}] {message}")
    if not condition:
        FAILURES.append(message)


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, **kw)


def test_self_test(binary: Path) -> None:
    print("Rust self-test (post/camera/metrics pure checks)")
    if not binary.exists():
        build = run(["cargo", "build", "--release", "-p", "voxy_app", "--example", "hair_lookdev"])
        check(build.returncode == 0, f"example builds (rc={build.returncode})")
    r = run([str(binary), "--self-test"])
    check(r.returncode == 0 and "HAIR LOOKDEV SELF-TEST PASS" in r.stdout, "hair_lookdev --self-test passes")


def test_manifest(out: Path) -> None:
    print("Evidence manifest / provenance / scope / size")
    ok, errors, info = rl.selfcheck(out, verbose=False)
    check(ok, f"render_hair_lookdev selfcheck passes ({len(errors)} errors)")
    for e in errors:
        print("     ", e)
    metrics = json.loads((out / "metrics.json").read_text())
    summary = json.loads((out / "summary.json").read_text())
    prov = json.loads((out / "provenance.json").read_text())
    check(len(metrics["presets"]) == 10, f"10 presets ({len(metrics['presets'])})")
    check(metrics["views"] == rl.VIEWS, "5 hair-focused views in order")
    check(len(metrics["frames"]) == 50, f"50 studio frames ({len(metrics['frames'])})")
    check(len([f for f in metrics["frames"] if "ab_flat" in f]) == 20, "20 flat/studio A/B pairs")
    check(len([f for f in metrics["frames"] if "v2_vs_v1" in f]) == 20, "20 v1/v2 before/after pairs")
    check(len([f for f in metrics["frames"] if "v1" in f]) == 20, "20 round-34 v1 frames recorded")
    check(len(metrics["references"]) == 4, "4 reference boards + diagnostics")
    check(metrics["determinism"].get("flat_bytes_identical") is True, "flat determinism identical")
    check(metrics["determinism"].get("v1_bytes_identical") is True, "round-34 v1 determinism identical")
    check(metrics["determinism"].get("studio_bytes_identical") is True, "v2 studio determinism identical")
    for preset in rl.PRESETS:
        check((out / "frames" / f"{preset}-closeup.jpg").is_file(), f"frame {preset}-closeup.jpg")
        check((out / "ab-flat" / f"{preset}-back.jpg").is_file(), f"flat A/B {preset}-back.jpg")
        check((out / "v1" / f"{preset}-back.jpg").is_file(), f"round-34 v1 frame {preset}-back.jpg")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v1-v2-sheet.jpg"):
        check((out / sheet).is_file() and (out / sheet).stat().st_size > 30000, f"sheet {sheet}")
    for style, _, _, _ in rl.REFERENCES:
        board = out / "reference-boards" / f"board-{style}.jpg"
        check(board.is_file() and board.stat().st_size > 30000, f"reference board {style} ({board.stat().st_size if board.exists() else 0} B)")
    mib = rl.tree_bytes(out) / 1048576
    check(20.0 <= mib <= 30.0, f"evidence size {mib:.2f} MiB in 20-30 MiB budget")
    g = prov["git"]
    check("anatomy/HDR" in g.get("filtered_scope", ""), "filtered_scope names anatomy/HDR only")
    check(g.get("status_filtered_external", 0) > 0, f"anatomy/HDR filtered entries recorded ({g.get('status_filtered_external')})")
    check(isinstance(g.get("non_hair_external_entries"), int), f"non_hair_external_entries recorded ({g.get('non_hair_external_entries')})")
    check(not any(("photoreal-anatomy" in l or "hotel_room" in l or "lythwood" in l) for l in g.get("status", [])), "no anatomy/HDR entry in kept status")
    check(len(prov["outputs"]) >= 50 + 20 + 20 + 3 + 4 + 2, f"provenance lists {len(prov['outputs'])} outputs")
    check(prov.get("refresh_mode", "").startswith("full") or prov.get("refresh_mode", "").startswith("refresh_only"), f"provenance refresh mode: {prov.get('refresh_mode')}")
    check("NOT photorealistic" in prov.get("status_callout", ""), "provenance carries NOT-photorealistic callout")
    # A/B: no added structure; modest luma change
    worst_edge = max(f["ab_flat"]["edge_energy_ratio"] for f in metrics["frames"] if "ab_flat" in f)
    worst_hf = max(f["ab_flat"]["hf_energy_ratio"] for f in metrics["frames"] if "ab_flat" in f)
    deltas = [f["ab_flat"]["mean_luma_delta_pct"] for f in metrics["frames"] if "ab_flat" in f]
    check(0.7 <= worst_edge <= 1.4 and 0.7 <= worst_hf <= 1.6, f"A/B edge/hf ratios bounded (max edge {worst_edge:.3f}, max hf {worst_hf:.3f})")
    check(all(abs(d) < 25 for d in deltas), f"A/B mean-luma deltas modest ({min(deltas):+.2f}%..{max(deltas):+.2f}%)")
    # v1 -> v2: hair detail preserved (no subject blur), background changed, DOF proof
    v1v2 = [f["v2_vs_v1"] for f in metrics["frames"] if "v2_vs_v1" in f]
    hair_edge = [v["hair"]["edge_energy_ratio"] for v in v1v2]
    hair_hf = [v["hair"]["hf_energy_ratio"] for v in v1v2]
    bg_diff = [v["background"]["mean_abs_diff_8bit"] for v in v1v2]
    check(all(0.85 <= r <= 1.35 for r in hair_edge), f"v1->v2 hair edge ratio near 1 (DOF never filters hair): {min(hair_edge):.3f}..{max(hair_edge):.3f}")
    check(all(0.85 <= r <= 1.35 for r in hair_hf), f"v1->v2 hair HF ratio near 1: {min(hair_hf):.3f}..{max(hair_hf):.3f}")
    check(all(d > 0.5 for d in bg_diff), f"v1->v2 background changed (mean abs diff {min(bg_diff):.2f}..{max(bg_diff):.2f}/255)")
    dof = metrics["post"]["dof_proof"]
    check(dof["subject_blur_sigma_px"] == 0.0 and dof["dof_sigma_px"] > 0.0, "DOF metadata: background blur only, subject sigma 0")
    check(0.05 <= dof["hf_energy_ratio"] <= 0.9, f"DOF proof: backdrop HF ratio {dof['hf_energy_ratio']:.3f} (<1, blurred)")
    check(dof["sharp_backdrop"]["hf_energy"] > 0.0, "DOF proof: sharp backdrop has HF energy")
    pstats = [f["portrait_stats"] for f in metrics["frames"]]
    check(sum(p["highlight_pixels"] for p in pstats) > 0, "bloom/halation: highlights fed on some frames")
    check(max(p["bloom_added_max_8bit"] for p in pstats) <= 255.0 * 0.41, f"bloom bounded (max added {max(p['bloom_added_max_8bit'] for p in pstats):.1f}/255)")
    check(any(p["highlight_pixels"] > 0 for p in pstats), "bloom stats present")
    face = metrics["best_face_path"]
    check("FemaleEyeSurface" in face["generated_eyes"] and face["generated_eyes"].startswith("active"), "generated eyes path active")
    check("atlas_for_parameters" in face["complexion"], "parameter-aware complexion atlas active")
    check("brows" in face["brows_lashes"].lower() or "FaceFeatures" in face["brows_lashes"], "brows/lashes path recorded")
    # Hair-only views declared and A/B only for flat views
    hair_only = {f["view"] for f in metrics["frames"] if f.get("hair_only_render")}
    check(hair_only == rl.HAIR_ONLY_VIEWS, f"hair-only views = {sorted(hair_only)}")
    for f in metrics["frames"]:
        check(f["hair_pixels"] > 2000, f"{f['key']} hair mask pixels {f['hair_pixels']}")
        check(f["camera"]["distance_m"] >= 0.23, f"{f['key']} camera distance {f['camera']['distance_m']:.2f} m")
    # Reference stats exist and are whole-image
    for r in metrics["references"]:
        st = r["reference_whole_image_stats"]
        check(st["pixels"] > 100_000 and 0.05 < st["mean_luma"] < 0.95, f"reference {r['style']} stats (luma {st['mean_luma']})")
        check("NOT A CALIBRATED MATCH" in r["note"], f"reference {r['style']} mismatch note present")
    check(summary["total_bytes"] == rl.tree_bytes(out), "summary total_bytes matches disk")
    check(summary["status"] == metrics["status"] and "NOT photorealistic" in summary["status"], "summary carries NOT-photorealistic status")


def test_docs(out: Path) -> None:
    print("Docs, honesty rubric and reference credits")
    doc = ROOT / "docs/hair-photorealism.md"
    readme = out / "README.md"
    credits = out / "references/CREDITS.md"
    check(doc.is_file() and doc.stat().st_size > 4000, "docs/hair-photorealism.md exists (>4 KB)")
    check(readme.is_file() and readme.stat().st_size > 1500, "lookdev README exists (>1.5 KB)")
    check(credits.is_file(), "references/CREDITS.md exists")
    text = doc.read_text()
    low = text.lower()
    check("not photorealistic" in low, "rubric explicitly states NOT photorealistic")
    check("not a calibrated match" in low, "rubric states references are not calibrated matches")
    for criterion in REQUIRED_RUBRIC:
        check(criterion in low, f"rubric covers '{criterion}'")
    check("perceptual" in low and ("not" in low or "no " in low), "rubric disclaims perceptual scores")
    check("hair-photorealism.md" in readme.read_text(), "README links docs/hair-photorealism.md")
    readme_text = readme.read_text().lower()
    for term in ("portrait", "dof", "bloom", "halation", "generated eyes", "background-only", "not photorealistic"):
        check(term in readme_text, f"README documents '{term}'")
    for term in ("v2", "portrait post", "depth of field", "dof", "bloom", "halation", "background", "generated eyes"):
        check(term in low, f"rubric documents '{term}'")
    check("lookdev" in text.lower(), "rubric references the lookdev evidence")
    cr = credits.read_text()
    for style, jpeg, author, _ in rl.REFERENCES:
        check(jpeg in cr and author in cr and "pexels.com" in cr, f"credits for {style}: {author}")
        p = out / "references" / jpeg
        check(p.is_file() and p.read_bytes()[:2] == b"\xff\xd8", f"reference JPEG {jpeg} present")
    check("Pexels License" in cr and "https://www.pexels.com/license/" in cr, "Pexels License cited")
    for _, _, author, _ in rl.REFERENCES:
        check(author in text, f"rubric credits {author}")
    check("no perceptual" in low or "no perceptual" in low, "rubric rejects perceptual overclaim")
    check("@@" not in text and "@@" not in readme.read_text(), "no unresolved placeholder tokens")


def test_determinism_rerun(binary: Path) -> None:
    print("Determinism: two separate 480x270 processes (braid,curly x back,closeup; v2+flat+v1)")
    if not binary.exists():
        check(False, f"binary missing for rerun: {binary}")
        return
    digests = []
    for attempt in ("a", "b"):
        tmp = Path(tempfile.mkdtemp(prefix=f"voxy-lookdev-det-{attempt}-"))
        r = run([str(binary), "--out-dir", str(tmp), "--only", "braid,curly", "--views", "back,closeup",
                 "--width", "480", "--height", "270", "--no-references", "--no-sheets"])
        check(r.returncode == 0, f"rerun {attempt} exits 0")
        hashes = {}
        for p in sorted((tmp / "frames").glob("*.jpg")) + sorted((tmp / "ab-flat").glob("*.jpg")) + sorted((tmp / "v1").glob("*.jpg")):
            hashes[p.relative_to(tmp).as_posix()] = hashlib.sha256(p.read_bytes()).hexdigest()
        digests.append(hashes)
        metrics = json.loads((tmp / "metrics.json").read_text())
        check(metrics["determinism"].get("flat_bytes_identical") is True
              and metrics["determinism"].get("v1_bytes_identical") is True
              and metrics["determinism"].get("studio_bytes_identical") is True,
              f"rerun {attempt} in-process determinism true (flat/v1/v2)")
    check(len(digests[0]) == 12 and digests[0] == digests[1], f"byte-identical across processes ({len(digests[0])} files: 4 v2 + 4 flat + 4 v1)")
    if digests[0] != digests[1]:
        for k in sorted(set(digests[0]) | set(digests[1])):
            if digests[0].get(k) != digests[1].get(k):
                print("      DIFF", k)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", type=Path, default=rl.DEFAULT_OUT)
    ap.add_argument("--skip-rerun", action="store_true")
    args = ap.parse_args()
    out = args.out_dir.resolve()
    binary = ROOT / "target/release/examples/hair_lookdev"
    print(f"hair lookdev tests: out={out}")
    test_self_test(binary)
    test_manifest(out)
    test_docs(out)
    if not args.skip_rerun:
        test_determinism_rerun(binary)
    else:
        print("(determinism rerun skipped)")
    print(f"\nHAIR LOOKDEV TESTS: {CHECKS - len(FAILURES)}/{CHECKS} checks passed, {len(FAILURES)} failed")
    if FAILURES:
        for f in FAILURES:
            print("  FAILED:", f)
        return 1
    print("HAIR LOOKDEV TESTS PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
