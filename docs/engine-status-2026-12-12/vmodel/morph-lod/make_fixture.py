#!/usr/bin/env python3
"""Deterministically regenerate the morph-LOD browser fixture base GLB.

Single skinned morph primitive (5 vertices, one joint, "Face" node):
- base geometry is the square plus tiny extra triangle used by the skinned
  fixture (base 9 indices, coarse square 6 indices, static error 0.008);
- one POSITION morph target translates every vertex by [0.12, 0, 0];
- "bob" clip translates root +0.3 Y and drives the morph weight 0 -> 1 over 1 s.

The checked-in `proof.lod` (morph archive magic VOXYMCD1, 467 bytes, SHA-256
9aa8e683d879187b8041e78cc0e2d445dda51555d22522f9f39226f39e7c65b3) is produced
by the authoring CLI:
  target/debug/voxy_editor --certify-lod project/base.glb project/coarse.indices
    project/proof.lod --weight-bound 0.5
Internally that runs generate_subdivided_lod_witnesses(source, coarse_square, 0)
+ encode_skinned_morph_lod_archive(mesh, &morph, &model.morph_target_names(0),
&[0.5], variants, MorphLodArchiveLimits { bytes:16MiB, positions:65_536,
levels:8, indices:1_572_864, cells:262_144, morphs:256, morph_vectors:1_500_000 })
and re-verifies the encoded bytes. The certified level-1 error is
0.00800000038 model units. The archive weight bound is deliberately 0.5 while
the clip reaches 1.0, so later ticks exercise the required uncertified-weight
fallback to exact base geometry (LOD0).

Usage (build `voxy_editor` first so proof.lod is regenerated too):
  python3 docs/engine-status-2026-12-12/vmodel/morph-lod/make_fixture.py
Then package with:
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/morph-lod/project \
    docs/engine-status-2026-12-12/vmodel/morph-lod/browser-morph-lod-vmodel.vpak
"""
import json
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[4]
PROJECT = Path(__file__).resolve().parent / "project"
COARSE_INDICES = [0, 1, 2, 0, 2, 3]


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
            "bufferView": len(views) - 1,
            "componentType": component,
            "count": len(values) // width,
            "type": kind,
        }
        if minmax:
            entry["min"], entry["max"] = minmax
        accessors.append(entry)
        return len(accessors) - 1

    positions = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.008]
    normals = [0.0, 0.0, 1.0] * 5
    joints = [0] * 20
    weights = [1.0, 0.0, 0.0, 0.0] * 5
    base_indices = [0, 1, 2, 0, 2, 3, 0, 1, 4]
    morph = [0.12, 0.0, 0.0] * 5
    position = accessor(positions, 5126, "VEC3", [[0.0, 0.0, 0.0], [1.0, 1.0, 0.008]], 34962)
    normal = accessor(normals, 5126, "VEC3", None, 34962)
    joint = accessor(joints, 5123, "VEC4", None, 34962)
    weight = accessor(weights, 5126, "VEC4", None, 34962)
    indices = accessor(base_indices, 5123, "SCALAR", None, 34963)
    morph_position = accessor(morph, 5126, "VEC3", [[0.12, 0.0, 0.0], [0.12, 0.0, 0.0]], 34962)
    time = accessor([0.0, 1.0], 5126, "SCALAR", [[0.0], [1.0]])
    translation = accessor([0.0, 0.0, 0.0, 0.0, 0.3, 0.0], 5126, "VEC3")
    weight_animation = accessor([0.0, 1.0], 5126, "SCALAR")

    document = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "root", "children": [1]},
            {"name": "Face", "mesh": 0, "skin": 0},
        ],
        "skins": [{"joints": [0]}],
        "meshes": [{"weights": [0.0], "primitives": [{
            "attributes": {
                "POSITION": position, "NORMAL": normal,
                "JOINTS_0": joint, "WEIGHTS_0": weight,
            },
            "indices": indices,
            "targets": [{"POSITION": morph_position}],
        }]}],
        "animations": [{
            "name": "bob",
            "samplers": [
                {"input": time, "output": translation, "interpolation": "LINEAR"},
                {"input": time, "output": weight_animation, "interpolation": "LINEAR"},
            ],
            "channels": [
                {"sampler": 0, "target": {"node": 0, "path": "translation"}},
                {"sampler": 1, "target": {"node": 1, "path": "weights"}},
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
    (PROJECT / "base.glb").write_bytes(glb)
    (PROJECT / "coarse.indices").write_text(
        " ".join(map(str, COARSE_INDICES)) + "\n")
    certifier = ROOT / "target/debug/voxy_editor"
    if certifier.is_file():
        subprocess.run([
            str(certifier), "--certify-lod",
            str(PROJECT / "base.glb"), str(PROJECT / "coarse.indices"),
            str(PROJECT / "proof.lod"), "--weight-bound", "0.5",
        ], check=True)


if __name__ == "__main__":
    main()
