#!/usr/bin/env python3
"""Evidence, docs and determinism tests for hair studio look-dev v5 (task-208).

Standard library only. Run after `tools/render_hair_lookdev.py`:

    python3 tools/test_hair_lookdev.py
    python3 tools/test_hair_lookdev.py --skip-rerun   # skip the 480x270 rerun

Checks: Rust self-test; provenance hashes/outputs/scope/size; 10 presets x 5 base
views + 5 macro presets x 3 macro views (65 frames); flat A/B; v3-before frames +
v3->v4 source-change comparison; depth-CoC DOF integrity on all 65 frames;
macro cameras; reference boards/credits; skin microdetail verification; docs
honesty/rubric; determinism by re-running a small subset with macro views twice
in separate processes.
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
    print("Rust self-test (post/camera/metrics pure checks, incl. macro cameras + depth DOF)")
    if not binary.exists():
        build = run(["cargo", "build", "--release", "-p", "voxy_app", "--example", "hair_lookdev"])
        check(build.returncode == 0, f"example builds (rc={build.returncode})")
    r = run([str(binary), "--self-test"])
    check(r.returncode == 0 and "HAIR LOOKDEV SELF-TEST PASS" in r.stdout, "hair_lookdev --self-test passes")


def test_manifest(out: Path) -> None:
    print("Evidence manifest / provenance / macro views / macro reference boards / depth-DOF / skin check / scope / size")
    ok, errors, info = rl.selfcheck(out, verbose=False)
    check(ok, f"render_hair_lookdev selfcheck passes ({len(errors)} errors)")
    for e in errors:
        print("     ", e)
    metrics = json.loads((out / "metrics.json").read_text())
    summary = json.loads((out / "summary.json").read_text())
    prov = json.loads((out / "provenance.json").read_text())
    check(len(metrics["presets"]) == 10, f"10 presets ({len(metrics['presets'])})")
    check(metrics["views"] == rl.VIEWS, "5 base views in order")
    check(metrics["macro_views"] == rl.MACRO_VIEWS, "3 macro views recorded")
    check(metrics["macro_presets"] == rl.MACRO_PRESETS, "5 macro presets recorded")
    check(len(metrics["frames"]) == 65, f"65 v5 studio frames = 50 base + 15 macro ({len(metrics['frames'])})")
    base = [f for f in metrics["frames"] if f["view"] not in rl.MACRO_VIEWS]
    macro = [f for f in metrics["frames"] if f["view"] in rl.MACRO_VIEWS]
    check(len(base) == 50, f"50 base frames kept ({len(base)})")
    check(len(macro) == 15, f"15 macro frames ({len(macro)})")
    for preset in rl.PRESETS:
        exp = rl.preset_views(preset)
        got = [f["view"] for f in metrics["frames"] if f["preset"] == preset]
        check(got == exp, f"{preset}: views {got} == {len(exp)} expected")
        check((out / "frames" / f"{preset}-closeup.jpg").is_file(), f"frame {preset}-closeup.jpg")
        check((out / "ab-flat" / f"{preset}-back.jpg").is_file(), f"flat A/B {preset}-back.jpg")
        check((out / "v4" / f"{preset}-back.jpg").is_file(), f"round-37 v4 before-frame {preset}-back.jpg")
        if preset in rl.MACRO_PRESETS:
            for mv in rl.MACRO_VIEWS:
                check((out / "frames" / f"{preset}-{mv}.jpg").is_file(), f"macro frame {preset}-{mv}.jpg")
        else:
            for mv in rl.MACRO_VIEWS:
                check(not (out / "frames" / f"{preset}-{mv}.jpg").exists(), f"no macro frame for {preset}-{mv}")
    check(len([f for f in metrics["frames"] if "ab_flat" in f]) == 20, "20 flat/v4 A/B pairs")
    check(len([f for f in metrics["frames"] if "v4" in f]) == 20, "20 round-37 v4 before-frame records")
    check(len([f for f in metrics["frames"] if "v5_vs_v4" in f]) == 20, "20 v4->v5 source-change comparisons")
    check(len(metrics["references"]) == 8, "8 reference boards = 4 base + 4 macro")
    det = metrics["determinism"]
    check(det.get("flat_bytes_identical") is True, "flat determinism identical")
    check(det.get("studio_bytes_identical") is True, "v5 depth-DOF (incl. macro code path) determinism identical")
    check(det.get("studio_post") == "studio-v5-depth-dof-macros", "determinism records studio-v5 post")
    for sheet in ("contact-sheet.jpg", "ab-sheet.jpg", "v4-v5-sheet.jpg", "macro-contact-sheet.jpg"):
        check((out / sheet).is_file() and (out / sheet).stat().st_size > 30000, f"sheet {sheet}")
    for key in rl.DOF_KEYS:
        for kind in ("depth", "coc"):
            p = out / "dof" / f"{kind}-{key}.jpg"
            check(p.is_file() and p.stat().st_size > 3000, f"DOF diagnostic dof/{kind}-{key}.jpg")
    for style, _, _, _ in rl.REFERENCES:
        board = out / "reference-boards" / f"board-{style}.jpg"
        check(board.is_file() and board.stat().st_size > 30000, f"reference board {style} ({board.stat().st_size if board.exists() else 0} B)")
    kinds = {r["style"]: r.get("kind") for r in metrics["references"]}
    check(sorted(s for s, k in kinds.items() if k == "base") == sorted(rl.BASE_REFERENCE_STYLES), "4 base reference boards recorded")
    check(sorted(s for s, k in kinds.items() if k == "macro") == sorted(rl.MACRO_REFERENCE_STYLES), "4 NEW macro reference boards recorded")
    macro_refs = [r for r in metrics["references"] if r.get("kind") == "macro"]
    check([r["render_key"] for r in macro_refs] == rl.MACRO_REFERENCE_KEYS, f"macro boards compare macro frames: {[r['render_key'] for r in macro_refs]}")
    check(all(r["render_key"] in {f"{p}-{v}" for p in rl.MACRO_PRESETS for v in rl.MACRO_VIEWS} for r in macro_refs), "macro reference render keys are macro-view frames")
    check(all("NOT A CALIBRATED MATCH" in r["note"] for r in macro_refs), "all macro boards carry NOT A CALIBRATED MATCH note")
    check(all("macro" in r["board"].lower() for r in macro_refs), "macro boards use board-macro-* filenames")
    check(len([r for r in metrics["references"] if r.get("kind") == "base"]) == 4, "base board count 4")
    mib = rl.tree_bytes(out) / 1048576
    check(36.0 <= mib <= 40.0, f"evidence size {mib:.2f} MiB in raised 36-40 MiB budget (prefer 36-39)")
    check(summary["total_mib"] == round(mib, 2), f"summary size {summary['total_mib']} matches disk {mib:.2f}")
    check(summary["frames"] == 65 and summary["macro_frames"] == 15 and summary["base_frames"] == 50, "summary base/macro frame counts")
    check(summary["reference_boards"] == 8 and summary["base_reference_boards"] == 4 and summary["macro_reference_boards"] == 4, "summary 8 boards (4 base + 4 macro)")
    check(summary["v4_frames"] == 20 and summary["v4_v5_pairs"] == 20, "summary v4/v5 counts")
    check("36" in " ".join(str(x) for x in summary["size_budget_mib"]) and "40" in " ".join(str(x) for x in summary["size_budget_mib"]), f"summary records raised budget {summary['size_budget_mib']}")
    g = prov["git"]
    check("anatomy/HDR" in g.get("filtered_scope", ""), "filtered_scope names anatomy/HDR only")
    check(g.get("status_filtered_external", 0) > 0, f"anatomy/HDR filtered entries recorded ({g.get('status_filtered_external')})")
    check(isinstance(g.get("non_hair_external_entries"), int), f"non_hair_external_entries recorded ({g.get('non_hair_external_entries')})")
    check(not any(("photoreal-anatomy" in l or "hotel_room" in l or "lythwood" in l) for l in g.get("status", [])), "no anatomy/HDR entry in kept status")
    check(len(prov["outputs"]) >= 65 + 20 + 20 + 4 + 8 + 12 + 2, f"provenance lists {len(prov['outputs'])} outputs")
    check(prov.get("refresh_mode", "").startswith("full") or prov.get("refresh_mode", "").startswith("refresh_only"), f"provenance refresh mode: {prov.get('refresh_mode')}")
    check("NOT photorealistic" in prov.get("status_callout", ""), "provenance carries NOT-photorealistic callout")
    # A/B flat -> v4
    worst_edge = max(f["ab_flat"]["edge_energy_ratio"] for f in metrics["frames"] if "ab_flat" in f)
    worst_hf = max(f["ab_flat"]["hf_energy_ratio"] for f in metrics["frames"] if "ab_flat" in f)
    deltas = [f["ab_flat"]["mean_luma_delta_pct"] for f in metrics["frames"] if "ab_flat" in f]
    check(0.7 <= worst_edge <= 1.4 and 0.7 <= worst_hf <= 1.6, f"A/B edge/hf ratios bounded (max edge {worst_edge:.3f}, max hf {worst_hf:.3f})")
    check(all(abs(d) < 25 for d in deltas), f"A/B mean-luma deltas modest ({min(deltas):+.2f}%..{max(deltas):+.2f}%)")
    # v4 -> v5: JPEG-domain source-change comparison (not post A/B); task-207 changed hair
    v34 = [f["v5_vs_v4"] for f in metrics["frames"] if "v5_vs_v4" in f]
    diffs = [max(v["hair"]["mean_abs_diff_8bit"], v["background"]["mean_abs_diff_8bit"]) for v in v34]
    check(all(d > 0.05 for d in diffs), f"v4->v5 shows source/render change in every pair (max mean abs diff {min(diffs):.2f}..{max(diffs):.2f}/255)")
    for side in ("hair", "background"):
        for k in ("edge_energy_ratio", "hf_energy_ratio"):
            vals = [v[side][k] for v in v34]
            check(all(0.2 <= x <= 3.0 for x in vals), f"v4->v5 {side} {k} sane ({min(vals):.3f}..{max(vals):.3f})")
    # DOF integrity on all 65 frames
    dofs = [f["dof"] for f in metrics["frames"]]
    check(any("Depth32Float" in d.get("depth_source", "") for d in dofs), "depth source recorded as 1x Depth32Float pass")
    check(sum(int(d["hair_pixels_blurred"]) for d in dofs) == 0, "DOF stats: 0 hair pixels blurred across all 65 frames")
    check(sum(int(d["pixels_blurred"]) for d in dofs) > 0, "DOF stats: pixels blurred")
    check(sum(int(d["non_hair_subject_pixels_blurred"]) for d in dofs) > 0, "DOF stats: some out-of-focus non-hair subject pixels blurred")
    check(all(abs(d["focus_m"] - f["camera"]["distance_m"]) < 0.01 for d, f in zip(dofs, metrics["frames"])), "DOF focus = camera target distance on all frames")
    check(any(d["fraction_of_frame_blurred"] > 0.1 for d in dofs), "DOF stats: meaningful blurred fraction")
    dof4 = metrics["post"]["dof_v5"]
    check(dof4["hair_pixels_pinned_coc_zero"] is True, "DOF metadata: hair pinned CoC 0")
    check("Depth32Float" in dof4["depth_source"], "DOF metadata: depth source")
    check("v4->v5" in dof4["hair_detail_proof"] and "not a post A/B" in dof4["hair_detail_proof"], "DOF metadata: v4->v5 semantics documented")
    dof2 = metrics["post"]["dof_proof_v2_backdrop_layer"]
    check(0.05 <= dof2["hf_energy_ratio"] <= 0.9, f"v2 backdrop-layer DOF proof HF ratio {dof2['hf_energy_ratio']:.3f}")
    # macro views: close cameras, hair coverage, hair sharp, background defocused, body inclusion
    for f in macro:
        check(0.09 <= f["camera"]["distance_m"] <= 1.15, f"{f['key']}: macro camera distance {f['camera']['distance_m']:.3f} m")
        check(f["camera"]["fov_deg"] <= 24.5, f"{f['key']}: macro fov {f['camera']['fov_deg']:.0f} deg")
        check(f["hair_only_render"] == (f["view"] != "macro-part"), f"{f['key']}: body inclusion {'head' if not f['hair_only_render'] else 'hair-only'}")
        check(f["hair_pixels"] > 100_000, f"{f['key']}: macro hair coverage {f['hair_pixels']}")
        check(f["dof"]["pixels_blurred"] > 0, f"{f['key']}: macro has blurred pixels ({f['dof']['pixels_blurred']} px)")
        if f["view"] == "macro-part":
            check(f["dof"]["background_pixels_blurred"] > 0, f"{f['key']}: real backdrop defocused ({f['dof']['background_pixels_blurred']} px)")
            check(f["dof"]["non_hair_subject_pixels_blurred"] <= 200, f"{f['key']}: head/scalp essentially sharp ({f['dof']['non_hair_subject_pixels_blurred']} non-hair subject px blurred)")
        check(f["dof"]["hair_pixels_blurred"] == 0, f"{f['key']}: macro hair pixels blurred = 0")
    check(sum(int(f["dof"]["non_hair_subject_pixels_blurred"]) for f in macro if f["view"] == "macro-part") > 0, "macro-part: far scalp/crown non-hair pixels defocused")
    # bloom
    pstats = [f["portrait_stats"] for f in metrics["frames"]]
    check(sum(p["highlight_pixels"] for p in pstats) > 0, "bloom/halation: highlights fed on some frames")
    check(max(p["bloom_added_max_8bit"] for p in pstats) <= 255.0 * 0.41, f"bloom bounded (max added {max(p['bloom_added_max_8bit'] for p in pstats):.1f}/255)")
    # face & skin microdetail verification
    face = metrics["best_face_path"]
    check("FemaleEyeSurface" in face["generated_eyes"] and face["generated_eyes"].startswith("active"), "generated eyes path active")
    check("atlas_for_parameters" in face["complexion"], "parameter-aware complexion atlas active")
    check("brows" in face["brows_lashes"].lower() or "FaceFeatures" in face["brows_lashes"], "brows/lashes path recorded")
    skin = face["skin_microdetail"]
    check("verified ACTIVE" in skin and "filtered_microheight" in skin and "parameters.r" in skin, "skin microdetail verified: pore/microheight/roughness reach body shader")
    check("not tint-only" in skin or "not tint only" in skin, "skin verification states not tint-only")
    check("no new wiring" in skin or "no new wire" in skin, "skin verification: no new wiring added")
    # hair-only views declared
    hair_only = {f["view"] for f in metrics["frames"] if f.get("hair_only_render")}
    check(hair_only == rl.HAIR_ONLY_VIEWS, f"hair-only views = {sorted(hair_only)}")
    for f in base:
        check(f["hair_pixels"] > 2000, f"{f['key']} hair mask pixels {f['hair_pixels']}")
        check(f["camera"]["distance_m"] >= 0.23, f"{f['key']} camera distance {f['camera']['distance_m']:.2f} m")
    for r in metrics["references"]:
        st = r["reference_whole_image_stats"]
        check(st["pixels"] > 100_000 and 0.05 < st["mean_luma"] < 0.95, f"reference {r['style']} stats (luma {st['mean_luma']})")
        check("NOT A CALIBRATED MATCH" in r["note"], f"reference {r['style']} mismatch note present")
        check(r.get("kind") in ("base", "macro"), f"reference {r['style']} kind recorded ({r.get('kind')})")
    check(summary["total_bytes"] == rl.tree_bytes(out), "summary total_bytes matches disk")
    check(summary["status"] == metrics["status"] and "NOT photorealistic" in summary["status"], "summary carries NOT-photorealistic status")


def test_docs(out: Path) -> None:
    print("Docs, honesty rubric, macro/v4 terms and reference credits")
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
    for term in ("portrait", "dof", "bloom", "halation", "generated eyes", "depth", "coc", "v5", "macro", "not photorealistic", "skin microdetail", "macro reference", "macro-braid", "macro-curly", "macro-part", "macro-end", "not calibrated"):
        check(term in readme_text, f"README documents '{term}'")
    for term in ("v5", "macro", "depth", "coc", "depth of field", "dof", "bloom", "halation", "background", "generated eyes", "stubble", "skin microdetail", "round 38", "macro reference", "macro-braid", "macro-curly", "macro-part", "macro-end", "not calibrated"):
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
    check("no perceptual" in low, "rubric rejects perceptual overclaim")
    check("±0.55 mm/axis" in text and "±2.25 mm/axis" in text and "≈±0.78 mm radial" in text and "≈±3.18 mm radial" in text, "rubric has corrected cluster jitter numbers (per-axis and radial)")
    check("20–75 mm" in text and "≈0.84 at 55 mm" in text, "rubric has corrected crown/whorl smooth falloff 20–75 mm")
    check("±1.1 mm" not in text and "±4.5 mm" not in text and "2.8/55 mm" not in text and "within 55 mm" not in text, "rubric has no stale jitter/crown numbers")
    check("pink band" in low and "dark crossing ribbon stroke" in low, "rubric documents pink scalp band + dark crossing ribbon stroke")
    check("no clean pink centre" not in low and "no clean bright pink centre" not in low, "rubric does not overclaim 'no clean pink centre'")
    check("clear-colour gradient" in low and "essentially sharp" in low, "rubric documents hair-only macro background caveat + macro-part sharp head")
    # verifier38 HIGH correction: round-38 visual claims must be the honest measured ones
    for phrase in ("do not show the claimed reduction", "at least as dark/wide as v4", "visual change is subtle",
                   "remain essentially unchanged", "recede", "−8.7%", "−5.8%", "3,572→4,367", "0.97/255", "0.93/255", "1.38×"):
        check(phrase in low, f"rubric carries verifier38 honest claim: '{phrase}'")
    for bad in ("noticeably thinner, lighter and shorter", "reads as finer striated strands", "no longer stacked rectangular tabs",
                "thin residual dark seam-root line", "thick arc now thin/shorter"):
        check(bad not in low, f"rubric has no overclaim '{bad}'")
    check("noticeably thinner" not in text and "thin residual dark seam-root line" not in text, "rubric removed overt round-38 overclaims")
    check("not visibly reduced" in low and "do not show the claimed reduction" in low, "rubric states the dark-stroke mitigation was NOT visibly reduced")
    hb = (ROOT / "docs/hair-ribbons.md").read_text().lower()
    check("do not show the claimed reduction" in hb and "do not claim" in hb and "visual effect is subtle" in hb and "recede" in hb, "hair-ribbons addendum + Round-38 section carry verifier38 corrections")
    check("noticeably thinner, lighter and shorter" not in hb and "no longer stacked rectangular tabs" not in hb, "hair-ribbons removed overclaims")
    rlow = readme.read_text().lower()
    check("±0.55 mm/axis" in readme.read_text() and "±2.25 mm/axis" in readme.read_text(), "README has corrected jitter numbers")
    check("20–75 mm" in readme.read_text() and "≈0.84 at 55 mm" in readme.read_text(), "README has corrected crown falloff")
    check("dark crossing ribbon stroke" in rlow and "pink band" in rlow, "README documents dark crossing stroke + pink band")
    check("clear-colour gradient" in rlow and "essentially sharp" in rlow, "README documents DOF caveat for hair-only macros/macro-part")
    for phrase in ("do not show the claimed reduction", "at least as dark/wide", "visual change is", "remain essentially unchanged",
                   "recede", "−8.7%", "−5.8%", "0.97/255", "0.93/255", "1.38×", "snapshot"):
        check(phrase in rlow, f"README carries verifier38 honest claim: '{phrase}'")
    check("noticeably thinner" not in rlow and "no longer stacked rectangular tabs" not in rlow, "README removed overt round-38 overclaims")
    check("not visibly reduced" in rlow and "not visibly reduced" in rlow, "README states the dark-stroke mitigation was NOT visibly reduced")
    check("@@" not in text and "@@" not in readme.read_text(), "no unresolved placeholder tokens")


def test_determinism_rerun(binary: Path) -> None:
    print("Determinism: two separate 480x270 processes (braid,chignon; back,closeup + 3 macro views; depth maps)")
    if not binary.exists():
        check(False, f"binary missing for rerun: {binary}")
        return
    digests = []
    for attempt in ("a", "b"):
        tmp = Path(tempfile.mkdtemp(prefix=f"voxy-lookdev-det-{attempt}-"))
        r = run([str(binary), "--out-dir", str(tmp), "--only", "braid,chignon", "--views",
                 "back,closeup,macro-braid,macro-end,macro-part", "--width", "480", "--height", "270",
                 "--no-references", "--no-sheets"])
        check(r.returncode == 0, f"rerun {attempt} exits 0")
        hashes = {}
        for p in (sorted((tmp / "frames").glob("*.jpg")) + sorted((tmp / "ab-flat").glob("*.jpg"))
                  + sorted((tmp / "dof").glob("*.jpg"))):
            hashes[p.relative_to(tmp).as_posix()] = hashlib.sha256(p.read_bytes()).hexdigest()
        digests.append(hashes)
        metrics = json.loads((tmp / "metrics.json").read_text())
        check(metrics["determinism"].get("flat_bytes_identical") is True
              and metrics["determinism"].get("studio_bytes_identical") is True
              and metrics["determinism"].get("studio_post") == "studio-v5-depth-dof-macros",
              f"rerun {attempt} in-process determinism true (flat/v5 + depth incl. macro camera path)")
        check(len(metrics["frames"]) == 10, f"rerun {attempt}: 2 presets x 5 explicit views = 10 frames ({len(metrics['frames'])})")
        check(any(f["view"].startswith("macro-") for f in metrics["frames"]), f"rerun {attempt}: includes macro views")
    check(len(digests[0]) == 20 and digests[0] == digests[1],
          f"byte-identical across processes ({len(digests[0])} files: 10 frames + 4 flat + 6 depth/CoC maps)")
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
    print(f"hair lookdev v4 tests: out={out}")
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
