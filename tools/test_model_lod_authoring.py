#!/usr/bin/env python3
"""Acceptance for `voxy_editor --certify-lod` deterministic LOD authoring.

Reproduces the checked-in static, skinned and morph-aware fixture certificates
byte-identically, checks deterministic reruns, and verifies bounded error
reporting for invalid indices, impossible limits and mismatched kinds.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
VM = ROOT / "docs/engine-status-2026-12-12/vmodel"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(binary, arguments, expected_success=True):
    result = subprocess.run(
        [str(binary), "--certify-lod", *map(str, arguments)],
        capture_output=True, text=True, timeout=120,
    )
    if expected_success and result.returncode != 0:
        raise RuntimeError(f"certify-lod failed ({result.returncode}): {result.stderr or result.stdout}")
    if not expected_success and result.returncode == 0:
        raise RuntimeError(f"certify-lod unexpectedly succeeded: {result.stdout}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/voxy_editor")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error(f"build the editor binary first: {binary}")
    evidence = {"passed": False, "binary": str(binary), "cases": {}}
    with tempfile.TemporaryDirectory(prefix="voxy-lod-authoring-") as directory:
        work = Path(directory)
        cases = [
            (
                "static",
                [VM / "project/base.obj", VM / "project/lod-1.obj",
                 "--kind", "static", "--search", "indexed", "--depth", "1",
                 "--triangle-budget", "1000000"],
                VM / "project/proof.lod",
            ),
            (
                "skinned",
                [VM / "skinned/project/base.glb", None],
                VM / "skinned/project/proof.lod",
            ),
            (
                "morph",
                [VM / "morph-lod/project/base.glb", None, "--weight-bound", "0.5"],
                VM / "morph-lod/project/proof.lod",
            ),
            (
                "parts",
                [VM / "parts/project/base.glb", VM / "parts/project/coarse.indices",
                 "--kind", "static"],
                VM / "parts/project/proof.lod",
            ),
            (
                "textured-gltf",
                [VM / "textured/project/base.glb", VM / "textured/project/coarse.indices",
                 "--kind", "static"],
                VM / "textured/project/proof.lod",
            ),
            (
                "textured-obj",
                [VM / "textured/project/base.obj", VM / "textured/project/coarse.indices",
                 "--kind", "static"],
                VM / "textured/project/obj.lod",
            ),
            (
                "parts-lod-whole",
                [VM / "parts-lod/project/base.glb", VM / "parts-lod/project/coarse.indices",
                 "--kind", "static"],
                VM / "parts-lod/project/proof.lod",
            ),
            (
                "parts-lod-left",
                [VM / "parts-lod/project/base.glb", VM / "parts-lod/project/left.indices",
                 "--kind", "static", "--part", "1"],
                VM / "parts-lod/project/left.lod",
            ),
            (
                "parts-lod-right",
                [VM / "parts-lod/project/base.glb", VM / "parts-lod/project/right.indices",
                 "--kind", "static", "--part", "2"],
                VM / "parts-lod/project/right.lod",
            ),
        ]
        for name, arguments, expected in cases:
            if arguments[1] is None:
                indices = work / f"{name}.indices"
                values = [0, 1, 2, 0, 2, 3]
                indices.write_text(" ".join(map(str, values)) + "\n")
                arguments = [arguments[0], indices, *arguments[2:]]
            output = work / f"{name}.lod"
            rerun = work / f"{name}-rerun.lod"
            first = run(binary, [*arguments, output])
            run(binary, [*arguments, rerun])
            if output.read_bytes() != rerun.read_bytes():
                raise RuntimeError(f"{name}: repeated runs are not byte-identical")
            if output.read_bytes() != expected.read_bytes():
                raise RuntimeError(
                    f"{name}: archive mismatch (got {sha256(output)}, expected {sha256(expected)})")
            evidence["cases"][name] = {
                "archive_bytes": output.stat().st_size,
                "sha256": sha256(output),
                "fixture_sha256": sha256(expected),
                "stdout": first.stdout.strip(),
            }
            print(name, "PASS", sha256(output)[:16], flush=True)

        # Invalid coarse indices, impossible limits and a kind mismatch reject
        # without writing an output file.
        bad_indices = work / "bad.indices"
        bad_indices.write_text("0 1 99\n")
        invalid = work / "invalid.lod"
        run(binary, [VM / "skinned/project/base.glb", bad_indices, invalid], False)
        if invalid.exists():
            raise RuntimeError("failed run wrote an output file")
        run(binary, [VM / "skinned/project/base.glb", VM / "parts/project/coarse.indices",
                     invalid, "--limits", "bytes=16"], False)
        if invalid.exists():
            raise RuntimeError("limit-exhausted run wrote an output file")
        run(binary, [VM / "morph-lod/project/base.glb", VM / "parts/project/coarse.indices",
                     invalid, "--kind", "skinned"], False)
        run(binary, [VM / "parts-lod/project/base.glb", VM / "parts-lod/project/left.indices",
                     invalid, "--part", "0"], False)
        run(binary, [VM / "textured/project/base.obj", VM / "textured/project/coarse.indices",
                     invalid, "--part", "1"], False)
        run(binary, [VM / "morph-lod/project/base.glb", VM / "parts/project/coarse.indices",
                     invalid, "--part", "1"], False)
        evidence["rejections"] = [
            "out-of-range coarse index",
            "archive byte limit",
            "skinned kind on morph base",
            "non-mesh part node",
            "part selection on OBJ base",
            "part selection on animated base",
        ]
        print("rejections PASS", flush=True)
        # The authored default morph bounds are accepted when no explicit bound is given.
        default_morph = work / "morph-default.lod"
        morph_indices = work / "morph-default.indices"
        morph_indices.write_text("0 1 2 0 2 3\n")
        run(binary, [VM / "morph-lod/project/base.glb", morph_indices, default_morph])
        evidence["cases"]["morph-authored-bounds"] = {
            "archive_bytes": default_morph.stat().st_size,
            "sha256": sha256(default_morph),
        }
        evidence["passed"] = True
    text = json.dumps(evidence, indent=2) + "\n"
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(text)
    print(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
