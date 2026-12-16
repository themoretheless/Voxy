#!/usr/bin/env python3
"""Deterministically regenerate the per-part certified static LOD browser fixture.

Reuses the model-parts GLB (node 0 root; node 1 red Left; node 2 green Right)
and adds whole plus per-part certificates:
- `proof.lod`: whole combined-mesh certificate (coarse drops both tiny triangles);
- `left.lod` / `right.lod`: per-node certificates produced with
  `voxy_editor --certify-lod --part 1/2`, certified against each node's local
  mesh;
- `model.vmodel`: `parts: [{node:1, certificate:"left.lod"},
  {node:2, certificate:"right.lod"}]`.

Scene objects:
- `part-near` (node 2, green, scale 4): per-part base level (desired 0);
- `part-far` (node 1, red, scale 0.8): per-part coarse level (desired 1);
- `part-fallback` (raw GLB, node 2, green, scale 4): base geometry fallback
  without any certified LOD telemetry.

Usage:
  cargo build --locked -p voxy_editor --bin voxy_editor
  python3 docs/engine-status-2026-12-12/vmodel/parts-lod/make_fixture.py
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/parts-lod/project \
    docs/engine-status-2026-12-12/vmodel/parts-lod/browser-parts-lod.vpak
"""
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = Path(__file__).resolve().parent
PROJECT = FIXTURE / "project"
PARTS_PROJECT = FIXTURE.parent / "parts" / "project"
COARSE_PART = [0, 1, 2, 0, 2, 3]
COARSE_WHOLE = COARSE_PART + [index + 5 for index in COARSE_PART]


def object_(identity, translation, scale, model, part=None):
    components = {
        "editor.model.v1": model,
        "editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": True},
    }
    if part is not None:
        components["editor.model-part.v1"] = {"node": part}
    return {
        "id": identity, "parent": None, "name": identity, "active": True,
        "translation": translation, "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [scale, scale, scale], "components": components,
    }


def scene():
    return {
        "version": 1,
        "objects": [
            object_("part-near", [3.6, 0.5, 0.0], 4.0, "mesh", 2),
            object_("part-far", [-5.5, -3.7, 0.0], 0.8, "mesh", 1),
            object_("part-fallback", [-3.6, 0.5, 0.0], 4.0, "raw", 2),
            {
                "id": "camera", "parent": None, "name": "camera", "active": True,
                "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"editor.camera.v1": {
                    "legacy": False, "perspective": True,
                    "target": [0.0, 0.0, 0.0], "distance": 8.0,
                    "yaw": 0.0, "pitch": 0.0,
                }},
            },
            {
                "id": "sun", "parent": None, "name": "sun", "active": True,
                "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"editor.light.v1": {
                    "direction": [-0.5, 0.85, 0.66], "intensity": 1.18,
                }},
            },
        ],
    }


def main():
    PROJECT.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(PARTS_PROJECT / "base.glb", PROJECT / "base.glb")
    (PROJECT / "coarse.indices").write_text(" ".join(map(str, COARSE_WHOLE)) + "\n")
    (PROJECT / "left.indices").write_text(" ".join(map(str, COARSE_PART)) + "\n")
    (PROJECT / "right.indices").write_text(" ".join(map(str, COARSE_PART)) + "\n")
    certifier = ROOT / "target/debug/voxy_editor"
    if not certifier.is_file():
        raise SystemExit(f"build {certifier} first, then rerun to produce certificates")
    for base, coarse, output, part in [
        ("base.glb", "coarse.indices", "proof.lod", None),
        ("base.glb", "left.indices", "left.lod", 1),
        ("base.glb", "right.indices", "right.lod", 2),
    ]:
        command = [
            str(certifier), "--certify-lod",
            str(PROJECT / base), str(PROJECT / coarse), str(PROJECT / output),
            "--kind", "static", "--depth", "0",
        ]
        if part is not None:
            command += ["--part", str(part)]
        subprocess.run(command, check=True)
    (PROJECT / "model.vmodel").write_text(json.dumps({
        "version": 1, "base": "base.glb", "certificate": "proof.lod",
        "parts": [
            {"node": 1, "certificate": "left.lod"},
            {"node": 2, "certificate": "right.lod"},
        ],
    }, separators=(",", ":")) + "\n")
    (PROJECT / "assets.json").write_text(json.dumps({
        "version": 1,
        "assets": [
            {"asset": "mesh", "source": "model.vmodel"},
            {"asset": "raw", "source": "base.glb"},
        ],
    }, separators=(",", ":")) + "\n")
    (PROJECT / "project.voxy").write_text(json.dumps({
        "version": 1,
        "name": "Browser Part LOD",
        "asset_manifest": "assets.json",
        "startup_scene": "main.scene.json",
    }, indent=2) + "\n")
    (PROJECT / "main.scene.json").write_text(
        json.dumps(scene(), separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
