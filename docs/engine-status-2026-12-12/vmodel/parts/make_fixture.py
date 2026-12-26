#!/usr/bin/env python3
"""Deterministically regenerate the model-parts `.vmodel` browser fixture.

Static GLB layout:
- node 0 "root" (container, no mesh, children [1, 2]);
- node 1 "Left": red quad + tiny extra triangle E=(0, -0.5, 0.008), translation [-0.55, 0, 0];
- node 2 "Right": green quad + tiny extra triangle, translation [0.55, 0, 0].

The coarse index list drops each tiny extra triangle, so the certified static
level-1 error is 0.008 model units. Scene objects exercise:
- whole-model certified LOD: `whole-near` (base) and `whole-far` (coarse);
- direct `editor.model-part.v1`: `part-direct` (node 2, green) and `part-raw`
  (raw GLB asset, node 1, red);
- expanded hierarchy container `editor.model-part.v1 {node: 4294967295}` with
  `hier-left`/`hier-right` children (container draws nothing);
- empty container `container-empty` (must draw nothing).

Usage:
  cargo build --locked -p voxy_editor --bin voxy_editor
  python3 docs/engine-status-2026-12-12/vmodel/parts/make_fixture.py
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/parts/project \
    docs/engine-status-2026-12-12/vmodel/parts/browser-model-parts.vpak
"""
import json
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[4]
PARTS = Path(__file__).resolve().parent
PROJECT = PARTS / "project"
MAX_PART = 4294967295

LEFT_POSITIONS = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0],
                  [-0.5, 0.5, 0.0], [0.0, -0.5, 0.008]]
BASE_INDICES = [0, 1, 2, 0, 2, 3, 0, 1, 4]
COARSE_INDICES = [0, 1, 2, 0, 2, 3]
COARSE_COMBINED = COARSE_INDICES + [index + 5 for index in COARSE_INDICES]


def align(data, size):
    while len(data) % size:
        data.append(0)


def build_glb():
    data = bytearray()
    views = []
    accessors = []

    def accessor(values, component, kind, count, minmax=None, target=None):
        align(data, 4 if component == 5126 else 2)
        offset = len(data)
        for value in values:
            data.extend(struct.pack("<f" if component == 5126 else "<H", value))
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(data) - offset,
                      **({"target": target} if target else {})})
        entry = {"bufferView": len(views) - 1, "componentType": component,
                 "count": count, "type": kind}
        if minmax:
            entry["min"], entry["max"] = minmax
        accessors.append(entry)
        return len(accessors) - 1

    def vec3(points):
        return [value for point in points for value in point]

    normals = [[0.0, 0.0, 1.0]] * 5
    position_left = accessor(
        vec3(LEFT_POSITIONS), 5126, "VEC3", 5,
        [[-0.5, -0.5, 0.0], [0.5, 0.5, 0.008]], 34962)
    position_right = accessor(
        vec3(LEFT_POSITIONS), 5126, "VEC3", 5,
        [[-0.5, -0.5, 0.0], [0.5, 0.5, 0.008]], 34962)
    normal_left = accessor(vec3(normals), 5126, "VEC3", 5, None, 34962)
    normal_right = accessor(vec3(normals), 5126, "VEC3", 5, None, 34962)
    indices_left = accessor(BASE_INDICES, 5123, "SCALAR", len(BASE_INDICES), None, 34963)
    indices_right = accessor(BASE_INDICES, 5123, "SCALAR", len(BASE_INDICES), None, 34963)

    document = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "root", "children": [1, 2]},
            {"name": "Left", "mesh": 0, "translation": [-0.55, 0.0, 0.0]},
            {"name": "Right", "mesh": 1, "translation": [0.55, 0.0, 0.0]},
        ],
        "materials": [
            {"name": "LeftRed", "pbrMetallicRoughness": {"baseColorFactor": [0.85, 0.08, 0.06, 1.0]}},
            {"name": "RightGreen", "pbrMetallicRoughness": {"baseColorFactor": [0.08, 0.8, 0.12, 1.0]}},
        ],
        "meshes": [
            {"name": "LeftMesh", "primitives": [{
                "attributes": {"POSITION": position_left, "NORMAL": normal_left},
                "indices": indices_left, "material": 0}]},
            {"name": "RightMesh", "primitives": [{
                "attributes": {"POSITION": position_right, "NORMAL": normal_right},
                "indices": indices_right, "material": 1}]},
        ],
        "buffers": [{"byteLength": len(data)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    encoded = json.dumps(document, separators=(",", ":")).encode()
    json_padded = (len(encoded) + 3) & ~3
    binary_padded = (len(data) + 3) & ~3
    total = 12 + 8 + json_padded + 8 + binary_padded
    return (
        b"glTF" + struct.pack("<II", 2, total)
        + struct.pack("<I", json_padded) + b"JSON" + encoded
        + b" " * (json_padded - len(encoded))
        + struct.pack("<I", binary_padded) + b"BIN\0" + bytes(data)
        + b"\0" * (binary_padded - len(data))
    )


def object_(identity, parent, translation, scale, components):
    return {
        "id": identity,
        "parent": parent,
        "name": identity,
        "active": True,
        "translation": translation,
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": scale,
        "components": components,
    }


def oriented(identity, parent, translation, scale, model, part):
    return object_(identity, parent, translation, scale, {
        "editor.model.v1": model,
        "editor.model-part.v1": {"node": part},
        "editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": True},
    })


def whole(identity, translation, scale):
    return object_(identity, None, translation, scale, {
        "editor.model.v1": "mesh",
        "editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": True},
    })


def scene():
    return {
        "version": 1,
        "objects": [
            whole("whole-near", [-3.6, 1.2, 0.0], [4.0, 4.0, 4.0]),
            whole("whole-far", [5.8, 2.6, 0.0], [0.6, 0.6, 0.6]),
            oriented("part-direct", None, [5.8, 0.9, 0.0], [1.4, 1.4, 1.4], "mesh", 2),
            oriented("part-raw", None, [-5.8, -2.6, 0.0], [1.4, 1.4, 1.4], "raw", 1),
            oriented("hierarchy", None, [1.5, -3.2, 0.0], [1.0, 1.0, 1.0], "mesh", MAX_PART),
            oriented("hier-left", "hierarchy", [-1.8, 0.0, 0.0], [1.4, 1.4, 1.4], "mesh", 1),
            oriented("hier-right", "hierarchy", [1.8, 0.0, 0.0], [1.4, 1.4, 1.4], "mesh", 2),
            oriented("container-empty", None, [2.4, 2.4, 0.0], [1.0, 1.0, 1.0], "mesh", MAX_PART),
            object_("camera", None, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], {
                "editor.camera.v1": {
                    "legacy": False, "perspective": True,
                    "target": [0.0, 0.0, 0.0], "distance": 8.0,
                    "yaw": 0.0, "pitch": 0.0,
                },
            }),
            object_("sun", None, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], {
                "editor.light.v1": {"direction": [-0.5, 0.85, 0.66], "intensity": 1.18},
            }),
        ],
    }


def main():
    PROJECT.mkdir(parents=True, exist_ok=True)
    (PROJECT / "base.glb").write_bytes(build_glb())
    (PROJECT / "coarse.indices").write_text(" ".join(map(str, COARSE_COMBINED)) + "\n")
    (PROJECT / "proof.lod").unlink(missing_ok=True)
    (PROJECT / "model.vmodel").write_text(
        json.dumps({"version": 1, "base": "base.glb", "certificate": "proof.lod"}) + "\n")
    (PROJECT / "assets.json").write_text(json.dumps({
        "version": 1,
        "assets": [
            {"asset": "mesh", "source": "model.vmodel"},
            {"asset": "raw", "source": "base.glb"},
        ],
    }, separators=(",", ":")) + "\n")
    (PROJECT / "project.voxy").write_text(json.dumps({
        "version": 1,
        "name": "Browser Model Parts",
        "asset_manifest": "assets.json",
        "startup_scene": "main.scene.json",
    }, indent=2) + "\n")
    (PROJECT / "main.scene.json").write_text(
        json.dumps(scene(), separators=(",", ":")) + "\n")
    certifier = ROOT / "target/debug/voxy_editor"
    if certifier.is_file():
        subprocess.run([
            str(certifier), "--certify-lod",
            str(PROJECT / "base.glb"), str(PROJECT / "coarse.indices"),
            str(PROJECT / "proof.lod"), "--kind", "static", "--depth", "0",
        ], check=True)
    else:
        raise SystemExit(f"build {certifier} first, then rerun to produce proof.lod")


if __name__ == "__main__":
    main()
