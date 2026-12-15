#!/usr/bin/env python3
"""Deterministically regenerate the skinned .vmodel base GLB and certificate.

The base is a 5-vertex skinned square with one tiny extra triangle (A-B-E,
E=(0.5, 0, 0.008)); the coarse level drops that triangle, so the certificate's
geometric error is 0.008 model units. A one-joint root translation animation
("bob", 0 -> 0.3 +Y over 1 s) moves both near/far instances between captures.

Usage:
  python3 docs/engine-status-2026-12-12/vmodel/skinned/make_fixture.py
Then package with:
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/skinned/project \
    docs/engine-status-2026-12-12/vmodel/skinned/browser-skinned-vmodel.vpak
"""
import json
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[4]
PROJECT = Path(__file__).resolve().parent / "project"
CERTIFIER = ROOT / "target/debug/examples/certify_skinned_lod"

POSITIONS = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.5, 0.0, 0.008],
]
BASE_INDICES = [0, 1, 2, 0, 2, 3, 0, 1, 4]
COARSE_INDICES = [0, 1, 2, 0, 2, 3]


def build_glb():
    binary = bytearray()
    for point in POSITIONS:
        binary += struct.pack("<3f", *point)
    for _ in POSITIONS:
        binary += struct.pack("<3f", 0.0, 0.0, 1.0)
    for _ in POSITIONS:
        binary += struct.pack("<4H", 0, 0, 0, 0)
    for _ in POSITIONS:
        binary += struct.pack("<4f", 1.0, 0.0, 0.0, 0.0)
    for index in BASE_INDICES:
        binary += struct.pack("<H", index)
    binary += struct.pack("<2f", 0.0, 1.0)
    binary += struct.pack("<3f", 0.0, 0.0, 0.0)
    binary += struct.pack("<3f", 0.0, 0.3, 0.0)
    document = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "root", "children": [1]}, {"mesh": 0, "skin": 0}],
        "skins": [{"joints": [0]}],
        "meshes": [{"primitives": [{
            "attributes": {"POSITION": 0, "NORMAL": 1, "JOINTS_0": 2, "WEIGHTS_0": 3},
            "indices": 4,
        }]}],
        "animations": [{
            "name": "bob",
            "samplers": [{"input": 5, "output": 6, "interpolation": "LINEAR"}],
            "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}],
        }],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 5, "type": "VEC3",
             "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.008]},
            {"bufferView": 1, "componentType": 5126, "count": 5, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": 5, "type": "VEC4"},
            {"bufferView": 3, "componentType": 5126, "count": 5, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5123, "count": 9, "type": "SCALAR"},
            {"bufferView": 5, "componentType": 5126, "count": 2, "type": "SCALAR",
             "min": [0.0], "max": [1.0]},
            {"bufferView": 6, "componentType": 5126, "count": 2, "type": "VEC3"},
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 60, "target": 34962},
            {"buffer": 0, "byteOffset": 60, "byteLength": 60, "target": 34962},
            {"buffer": 0, "byteOffset": 120, "byteLength": 40, "target": 34962},
            {"buffer": 0, "byteOffset": 160, "byteLength": 80, "target": 34962},
            {"buffer": 0, "byteOffset": 240, "byteLength": 18, "target": 34963},
            {"buffer": 0, "byteOffset": 258, "byteLength": 8},
            {"buffer": 0, "byteOffset": 266, "byteLength": 24},
        ],
        "buffers": [{"byteLength": len(binary)}],
    }
    encoded = json.dumps(document, separators=(",", ":")).encode()
    json_padded = (len(encoded) + 3) & ~3
    binary_padded = (len(binary) + 3) & ~3
    total = 12 + 8 + json_padded + 8 + binary_padded
    return (
        b"glTF" + struct.pack("<II", 2, total)
        + struct.pack("<I", json_padded) + b"JSON" + encoded + b" " * (json_padded - len(encoded))
        + struct.pack("<I", binary_padded) + b"BIN\0" + bytes(binary)
        + b"\0" * (binary_padded - len(binary))
    )


def main():
    PROJECT.mkdir(parents=True, exist_ok=True)
    (PROJECT / "base.glb").write_bytes(build_glb())
    with tempfile.TemporaryDirectory() as directory:
        coarse = Path(directory) / "coarse.txt"
        coarse.write_text(" ".join(map(str, COARSE_INDICES)) + "\n")
        subprocess.run(
            [str(CERTIFIER), str(PROJECT / "base.glb"), str(coarse), str(PROJECT / "proof.lod")],
            check=True,
        )


if __name__ == "__main__":
    main()
