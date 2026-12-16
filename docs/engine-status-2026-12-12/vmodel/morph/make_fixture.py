#!/usr/bin/env python3
"""Deterministically regenerate the mixed morph browser fixture GLB.

The model has two mesh nodes under one root joint:
- "Face": skinned red triangle with one POSITION/NORMAL morph target;
- "Rigid": non-morph green triangle (unified palette adds a synthetic joint).
The "move" clip rotates the root 25 degrees around Z, translates +0.35 Y,
and drives the Face morph weight from 0 to 1 over one second.

Usage:
  python3 docs/engine-status-2026-12-12/vmodel/morph/make_fixture.py
Then package with:
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/morph/project \
    docs/engine-status-2026-12-12/vmodel/morph/morph-mixed.vpak
"""
import json
import math
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parents[4]
PROJECT = Path(__file__).resolve().parent / "project"


def main():
    data = bytearray()
    views = []
    accessors = []

    def align(size):
        while len(data) % size:
            data.append(0)

    def accessor(values, component, kind, minmax=None, target=None):
        width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[kind]
        align(4 if component == 5126 else 2)
        offset = len(data)
        for value in values:
            data.extend(struct.pack("<f" if component == 5126 else "<H", value))
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(data) - offset})
        if target:
            views[-1]["target"] = target
        entry = {
            "bufferView": len(views) - 1, "componentType": component,
            "count": len(values) // width, "type": kind,
        }
        if minmax:
            entry["min"], entry["max"] = minmax
        accessors.append(entry)
        return len(accessors) - 1

    base0 = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
    delta0 = [0.6, 0.0, 0.0, 0.6, 0.2, 0.0, 0.2, 0.8, 0.0]
    normal_delta = [0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0]
    normals = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    base1 = [2.0, 0.0, 0.0, 3.0, 0.0, 0.0, 2.0, 1.0, 0.0]
    position0 = accessor(base0, 5126, "VEC3", [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0]], 34962)
    normal0 = accessor(normals, 5126, "VEC3", None, 34962)
    joint0 = accessor([0] * 12, 5123, "VEC4", None, 34962)
    weight0 = accessor([1.0, 0.0, 0.0, 0.0] * 3, 5126, "VEC4", None, 34962)
    indices = accessor([0, 1, 2], 5123, "SCALAR", None, 34963)
    target_position = accessor(delta0, 5126, "VEC3", [[0.2, 0.0, 0.0], [0.6, 0.8, 0.0]], 34962)
    target_normal = accessor(normal_delta, 5126, "VEC3", None, 34962)
    position1 = accessor(base1, 5126, "VEC3", [[2.0, 0.0, 0.0], [3.0, 1.0, 0.0]], 34962)
    normal1 = accessor(normals, 5126, "VEC3", None, 34962)
    time = accessor([0.0, 1.0], 5126, "SCALAR", [[0.0], [1.0]])
    translation = accessor([0.0, 0.0, 0.0, 0.0, 0.35, 0.0], 5126, "VEC3")
    angle = math.radians(25) / 2
    rotation = accessor(
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, math.sin(angle), math.cos(angle)], 5126, "VEC4"
    )
    weight_animation = accessor([0.0, 1.0], 5126, "SCALAR")

    document = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "root", "children": [1, 2]},
            {"name": "Face", "mesh": 0, "skin": 0},
            {"name": "Rigid", "mesh": 1},
        ],
        "skins": [{"joints": [0]}],
        "meshes": [
            {"weights": [0.0], "primitives": [{
                "attributes": {
                    "POSITION": position0, "NORMAL": normal0,
                    "JOINTS_0": joint0, "WEIGHTS_0": weight0,
                },
                "indices": indices,
                "targets": [{"POSITION": target_position, "NORMAL": target_normal}],
                "material": 0,
            }]},
            {"primitives": [{
                "attributes": {"POSITION": position1, "NORMAL": normal1},
                "indices": indices,
                "material": 1,
            }]},
        ],
        "materials": [
            {"name": "Red", "pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.05, 0.05, 1.0]}},
            {"name": "Green", "pbrMetallicRoughness": {"baseColorFactor": [0.05, 1.0, 0.05, 1.0]}},
        ],
        "animations": [{
            "name": "move",
            "samplers": [
                {"input": time, "output": translation, "interpolation": "LINEAR"},
                {"input": time, "output": rotation, "interpolation": "LINEAR"},
                {"input": time, "output": weight_animation, "interpolation": "LINEAR"},
            ],
            "channels": [
                {"sampler": 0, "target": {"node": 0, "path": "translation"}},
                {"sampler": 1, "target": {"node": 0, "path": "rotation"}},
                {"sampler": 2, "target": {"node": 1, "path": "weights"}},
            ],
        }],
        "buffers": [{"byteLength": len(data)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    encoded = json.dumps(document, separators=(",", ":")).encode()
    json_padded = (len(encoded) + 3) & ~3
    binary_padded = (len(data) + 3) & ~3
    total = 12 + 8 + json_padded + 8 + binary_padded
    glb = (
        b"glTF" + struct.pack("<II", 2, total)
        + struct.pack("<I", json_padded) + b"JSON" + encoded
        + b" " * (json_padded - len(encoded))
        + struct.pack("<I", binary_padded) + b"BIN\0" + bytes(data)
        + b"\0" * (binary_padded - len(data))
    )
    PROJECT.mkdir(parents=True, exist_ok=True)
    (PROJECT / "model.glb").write_bytes(glb)


if __name__ == "__main__":
    main()
