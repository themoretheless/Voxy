#!/usr/bin/env python3
"""Deterministically regenerate the textured certified-LOD browser fixture.

Both bases carry a 16x16 texture (left half red, right half green) and a tiny
bottom tab that the coarse index list drops (certified error ~0.012 units):
- `project/base.glb`: embedded texture, one textured material; the whole model
  auto-binds that single base texture to the certified LOD bundle.
- `project/base.obj`: UVs plus an explicit recipe `texture: "tex.png"` binding.
- `model.vmodel` / `obj.vmodel`: certified static LOD recipes for each base.

Scene objects exercise base (LOD0) and coarse (LOD1) textured draws:
- `gltf-near` / `obj-near` (scale 4): coarse error > 1.15 px, choose base level;
- `gltf-far` / `obj-far` (scale 0.8): coarse error <= 0.85 px, choose coarse level.

Usage:
  cargo build --locked -p voxy_editor --bin voxy_editor
  python3 docs/engine-status-2026-12-12/vmodel/textured/make_fixture.py
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/textured/project \
    docs/engine-status-2026-12-12/vmodel/textured/browser-textured-vmodel.vpak
"""
import json
from pathlib import Path
import struct
import subprocess
import zlib

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = Path(__file__).resolve().parent
PROJECT = FIXTURE / "project"

# Main quad plus a small bottom tab (vertices 4,5,6) dropped by coarse indices.
POSITIONS = [
    [-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0],
    [-0.25, -0.5, 0.0], [0.25, -0.5, 0.0], [0.0, -0.512, 0.0],
]
UVS = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0],
       [0.25, 0.0], [0.75, 0.0], [0.5, 0.0]]
BASE_INDICES = [0, 1, 2, 0, 2, 3, 4, 5, 6]
COARSE_INDICES = [0, 1, 2, 0, 2, 3]


def png_bytes():
    """16x16 RGB PNG: left 8 columns red (220,20,20), right 8 green (20,200,30)."""
    width = height = 16
    rows = bytearray()
    for _y in range(height):
        rows.append(0)
        for x in range(width):
            rows.extend((220, 20, 20) if x < width // 2 else (20, 200, 30))

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff))

    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
            + chunk(b"IEND", b""))


def align(data, size):
    while len(data) % size:
        data.append(0)


def build_glb(texture):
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

    positions = [value for point in POSITIONS for value in point]
    normals = [0.0, 0.0, 1.0] * len(POSITIONS)
    uvs = [value for uv in UVS for value in uv]
    position = accessor(positions, 5126, "VEC3", len(POSITIONS),
                        [[-0.5, -0.512, 0.0], [0.5, 0.5, 0.0]], 34962)
    normal = accessor(normals, 5126, "VEC3", len(POSITIONS), None, 34962)
    uv = accessor(uvs, 5126, "VEC2", len(POSITIONS), None, 34962)
    indices = accessor(BASE_INDICES, 5123, "SCALAR", len(BASE_INDICES), None, 34963)
    align(data, 4)
    image_offset = len(data)
    data.extend(texture)
    views.append({"buffer": 0, "byteOffset": image_offset, "byteLength": len(texture)})
    image_view = len(views) - 1

    document = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "TexturedQuad", "mesh": 0}],
        "materials": [{
            "name": "TexMat",
            "pbrMetallicRoughness": {
                "baseColorTexture": {"index": 0},
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
            },
        }],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"bufferView": image_view, "mimeType": "image/png"}],
        "meshes": [{"name": "TexturedMesh", "primitives": [{
            "attributes": {"POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv},
            "indices": indices, "material": 0}]}],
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


def obj_text():
    lines = []
    for position in POSITIONS:
        lines.append("v " + " ".join(f"{value:.6f}" for value in position))
    for uv in UVS:
        lines.append("vt " + " ".join(f"{value:.6f}" for value in uv))
    lines.append("vn 0.000000 0.000000 1.000000")
    for a, b, c in [(1, 2, 3), (1, 3, 4), (5, 6, 7)]:
        lines.append(f"f {a}/{a}/1 {b}/{b}/1 {c}/{c}/1")
    return "\n".join(lines) + "\n"


def object_(identity, translation, scale, model):
    return {
        "id": identity,
        "parent": None,
        "name": identity,
        "active": True,
        "translation": translation,
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [scale, scale, scale],
        "components": {
            "editor.model.v1": model,
            "editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": True},
        },
    }


def scene():
    return {
        "version": 1,
        "objects": [
            object_("gltf-near", [-3.6, 0.5, 0.0], 4.0, "mesh"),
            object_("obj-near", [3.6, 0.5, 0.0], 4.0, "obj"),
            object_("gltf-far", [-5.0, -3.6, 0.0], 0.5, "mesh"),
            object_("obj-far", [5.0, -3.6, 0.0], 0.5, "obj"),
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
    texture = png_bytes()
    (PROJECT / "tex.png").write_bytes(texture)
    (PROJECT / "base.glb").write_bytes(build_glb(texture))
    (PROJECT / "base.obj").write_text(obj_text())
    (PROJECT / "coarse.indices").write_text(" ".join(map(str, COARSE_INDICES)) + "\n")
    (PROJECT / "model.vmodel").write_text(json.dumps({
        "version": 1, "base": "base.glb", "certificate": "proof.lod",
    }) + "\n")
    (PROJECT / "obj.vmodel").write_text(json.dumps({
        "version": 1, "base": "base.obj", "certificate": "obj.lod", "texture": "tex.png",
    }) + "\n")
    (PROJECT / "assets.json").write_text(json.dumps({
        "version": 1,
        "assets": [
            {"asset": "mesh", "source": "model.vmodel"},
            {"asset": "obj", "source": "obj.vmodel"},
        ],
    }, separators=(",", ":")) + "\n")
    (PROJECT / "project.voxy").write_text(json.dumps({
        "version": 1,
        "name": "Browser Textured Vmodel",
        "asset_manifest": "assets.json",
        "startup_scene": "main.scene.json",
    }, indent=2) + "\n")
    (PROJECT / "main.scene.json").write_text(
        json.dumps(scene(), separators=(",", ":")) + "\n")
    certifier = ROOT / "target/debug/voxy_editor"
    if not certifier.is_file():
        raise SystemExit(f"build {certifier} first, then rerun to produce certificates")
    for base, coarse, output in [
        ("base.glb", "coarse.indices", "proof.lod"),
        ("base.obj", "coarse.indices", "obj.lod"),
    ]:
        subprocess.run([
            str(certifier), "--certify-lod",
            str(PROJECT / base), str(PROJECT / coarse), str(PROJECT / output),
            "--kind", "static", "--depth", "0",
        ], check=True)


if __name__ == "__main__":
    main()
