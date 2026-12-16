#!/usr/bin/env python3
"""Deterministically generate the browser decal texture fixture project.

Textures cover UV orientation, per-texture grouping, untextured white fallback,
missing-asset fallback, invalid-image fallback and a trigger-spawned finite
decal. Usage:

  python3 docs/engine-status-2026-12-12/vmodel/decals/make_fixture.py
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/decals/project \
    docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
"""
import json
from pathlib import Path
import struct
import zlib

PROJECT = Path(__file__).resolve().parent / "project"
TEXTURES = PROJECT / "textures"


def write_png(path: Path, width: int, height: int, rows: list[bytes]) -> None:
    if len(rows) != height or any(len(row) != width * 4 for row in rows):
        raise ValueError("invalid RGBA rows")
    raw = b"".join(b"\x00" + row for row in rows)

    def chunk(kind: bytes, payload: bytes) -> bytes:
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
        )

    data = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(data)


def quadrants() -> list[bytes]:
    # 8x8 RGBA: TL red, TR green, BL blue, BR yellow.
    palette = [
        [((255, 0, 0, 255)), ((0, 255, 0, 255))],
        [((0, 0, 255, 255)), ((255, 255, 0, 255))],
    ]
    rows = []
    for y in range(8):
        row = bytearray()
        for x in range(8):
            row.extend(palette[y // 4][x // 4])
        rows.append(bytes(row))
    return rows


def solid(color: tuple[int, int, int, int]) -> list[bytes]:
    return [bytes(color) * 8 for _ in range(8)]


def decal(identifier: str, name: str, x: float, y: float, size: float,
          color: list[float], texture: str | None) -> dict:
    component = {
        "size": [size, size],
        "color": color,
        "fade": True,
    }
    if texture is not None:
        component["texture"] = texture
    return {
        "id": identifier,
        "parent": None,
        "name": name,
        "active": True,
        "translation": [x, y, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0],
        "components": {"game.decal-3d.v1": component},
    }


def main() -> None:
    TEXTURES.mkdir(parents=True, exist_ok=True)
    write_png(TEXTURES / "burn.png", 8, 8, quadrants())
    write_png(TEXTURES / "soot.png", 8, 8, solid((255, 0, 255, 255)))
    write_png(TEXTURES / "trigger.png", 8, 8, solid((0, 255, 255, 255)))
    (TEXTURES / "broken.png").write_bytes(b"not a png")

    assets = {
        "version": 1,
        "assets": [
            {"asset": "decal-burn", "source": "textures/burn.png"},
            {"asset": "decal-soot", "source": "textures/soot.png"},
            {"asset": "decal-trigger", "source": "textures/trigger.png"},
            {"asset": "decal-broken", "source": "textures/broken.png"},
        ],
    }
    (PROJECT / "assets.json").write_text(
        json.dumps(assets, separators=(",", ":"), sort_keys=True) + "\n"
    )
    (PROJECT / "project.voxy").write_text(
        json.dumps(
            {
                "version": 1,
                "name": "Browser Decals",
                "asset_manifest": "assets.json",
                "startup_scene": "main.scene.json",
            },
            indent=2,
        )
        + "\n"
    )
    trigger_decal = {
        "size": [2.0, 2.0],
        "color": [1.0, 1.0, 1.0, 1.0],
        "lifetime": 0.75,
        "fade": True,
        "texture": "decal-trigger",
    }
    objects = [
        {
            "id": "camera",
            "parent": None,
            "name": "Camera",
            "active": True,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "editor.camera.v1": {
                    "legacy": False,
                    "perspective": True,
                    "target": [0.0, 0.0, 0.0],
                    "distance": 6.5,
                    "yaw": 0.0,
                    "pitch": 0.0,
                }
            },
        },
        decal("burn", "Burn quadrants", -3.6, 1.25, 2.0, [1.0, 1.0, 1.0, 1.0], "decal-burn"),
        decal("soot", "Soot magenta", -0.9, 1.25, 2.0, [1.0, 1.0, 1.0, 1.0], "decal-soot"),
        decal("untextured", "Untextured yellow", 1.8, 1.25, 2.0, [1.0, 1.0, 0.0, 1.0], None),
        decal("missing", "Missing texture blue", -3.6, -1.35, 2.0, [0.2, 0.4, 1.0, 1.0], "decal-missing"),
        decal("broken", "Broken texture green", 3.0, -1.35, 1.8, [0.2, 1.0, 0.2, 1.0], "decal-broken"),
        {
            "id": "trigger",
            "parent": None,
            "name": "Trigger decal",
            "active": True,
            "translation": [0.5, -1.35, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.box-trigger.v1": {"half_extents": [1.1, 0.9, 1.0]},
                "game.trigger-decal-3d.v1": {
                    "decal": trigger_decal,
                    "despawn_on_exit": True,
                },
            },
        },
        {
            "id": "collider",
            "parent": None,
            "name": "Trigger collider",
            "active": True,
            "translation": [0.5, -1.35, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {"game.box.v1": {"half_extents": [0.25, 0.25, 0.25]}},
        },
    ]
    (PROJECT / "main.scene.json").write_text(
        json.dumps({"version": 1, "objects": objects}, indent=2) + "\n"
    )


if __name__ == "__main__":
    main()
