#!/usr/bin/env python3
"""Deterministically generate the browser decal fixture projects.

Textures cover UV orientation, per-texture grouping, untextured white fallback,
missing-asset fallback, invalid-image fallback, oversized-dimension fallback,
trigger-exit despawn/keep behavior, texture budgets and trigger-spawned finite
decals. Usage:

  python3 docs/engine-status-2026-12-12/vmodel/decals/make_fixture.py
  rm -f docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/vmodel/decals/project \
    docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
  for name in exit over-budget byte-budget walk; do
    rm -f "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}.vpak"
    target/debug/voxy_editor --build-project \
      "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}-project" \
      "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}.vpak"
  done
"""
import json
from pathlib import Path
import struct
import zlib

DECALS = Path(__file__).resolve().parent
PROJECT = DECALS / "project"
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


def solid_rows(width: int, height: int, color: tuple[int, int, int, int]) -> list[bytes]:
    row = bytes(color) * width
    return [row for _ in range(height)]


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


def camera_object() -> dict:
    return {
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
    }


def write_project(directory: Path, name: str, assets: list[dict], objects: list[dict]) -> None:
    (directory / "assets.json").write_text(
        json.dumps({"version": 1, "assets": assets}, separators=(",", ":"), sort_keys=True) + "\n"
    )
    (directory / "project.voxy").write_text(
        json.dumps(
            {
                "version": 1,
                "name": name,
                "asset_manifest": "assets.json",
                "startup_scene": "main.scene.json",
            },
            indent=2,
        )
        + "\n"
    )
    (directory / "main.scene.json").write_text(
        json.dumps({"version": 1, "objects": objects}, indent=2) + "\n"
    )


def trigger_object(identifier: str, x: float, decal_component: dict, despawn: bool,
                   switch: dict | None = None) -> dict:
    components = {
        "game.box-trigger.v1": {"half_extents": [0.7, 0.7, 0.8]},
        "game.trigger-decal-3d.v1": {
            "decal": decal_component,
            "despawn_on_exit": despawn,
        },
    }
    if switch is not None:
        components["game.switch.v1"] = switch
    return {
        "id": identifier,
        "parent": None,
        "name": identifier,
        "active": True,
        "translation": [x, 0.9, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0],
        "components": components,
    }


def collider_object(identifier: str, x: float, group: str | None = None) -> dict:
    components = {"game.box.v1": {"half_extents": [0.3, 0.3, 0.3]}}
    if group is not None:
        components["game.group.v1"] = group
    return {
        "id": identifier,
        "parent": None,
        "name": identifier,
        "active": True,
        "translation": [x, 0.9, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0],
        "components": components,
    }


def write_basic_project() -> None:
    TEXTURES.mkdir(parents=True, exist_ok=True)
    write_png(TEXTURES / "burn.png", 8, 8, quadrants())
    write_png(TEXTURES / "soot.png", 8, 8, solid((255, 0, 255, 255)))
    write_png(TEXTURES / "trigger.png", 8, 8, solid((0, 255, 255, 255)))
    (TEXTURES / "broken.png").write_bytes(b"not a png")

    assets = [
        {"asset": "decal-burn", "source": "textures/burn.png"},
        {"asset": "decal-soot", "source": "textures/soot.png"},
        {"asset": "decal-trigger", "source": "textures/trigger.png"},
        {"asset": "decal-broken", "source": "textures/broken.png"},
    ]
    trigger_decal = {
        "size": [2.0, 2.0],
        "color": [1.0, 1.0, 1.0, 1.0],
        "lifetime": 0.75,
        "fade": True,
        "texture": "decal-trigger",
    }
    objects = [
        camera_object(),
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
    write_project(PROJECT, "Browser Decals", assets, objects)


def write_exit_project() -> None:
    directory = DECALS / "browser-decals-exit-project"
    textures = directory / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    write_png(textures / "soot.png", 8, 8, solid((255, 0, 255, 255)))
    write_png(textures / "trigger.png", 8, 8, solid((0, 255, 255, 255)))
    # 4097 px exceeds MAX_DECAL_TEXTURE_DIMENSION=4096 -> white fallback.
    write_png(textures / "oversized.png", 4097, 1, solid_rows(4097, 1, (255, 0, 0, 255)))

    assets = [
        {"asset": "decal-trigger", "source": "textures/trigger.png"},
        {"asset": "decal-soot", "source": "textures/soot.png"},
        {"asset": "decal-oversized", "source": "textures/oversized.png"},
    ]
    objects = [
        camera_object(),
        decal("missing", "Missing texture blue", -2.2, -1.35, 2.0,
              [0.2, 0.4, 1.0, 1.0], "decal-missing"),
        decal("oversized", "Oversized texture green", 2.2, -1.35, 2.0,
              [0.2, 1.0, 0.2, 1.0], "decal-oversized"),
        # Holds the pair forever; only finite lifetime expiry applies.
        trigger_object("hold-trigger", -4.5, {
            "size": [1.8, 1.8], "color": [1.0, 1.0, 1.0, 1.0],
            "lifetime": 0.75, "fade": True, "texture": "decal-trigger",
        }, True),
        collider_object("hold-collider", -4.5),
        # Enter disables the actor group; next tick emits Exit and removes the decal.
        trigger_object("exit-textured-trigger", -1.5, {
            "size": [1.8, 1.8], "color": [1.0, 1.0, 1.0, 1.0],
            "lifetime": 10.0, "fade": True, "texture": "decal-trigger",
        }, True, {"actor": "exit-actor", "enable": [], "disable": ["exit-actor"]}),
        collider_object("exit-textured-collider", -1.5, "exit-actor"),
        # Untextured (white fallback) exit trigger.
        trigger_object("exit-untextured-trigger", 1.5, {
            "size": [1.8, 1.8], "color": [1.0, 1.0, 0.0, 1.0],
            "lifetime": 10.0, "fade": True,
        }, True, {"actor": "fallback-actor", "enable": [], "disable": ["fallback-actor"]}),
        collider_object("exit-untextured-collider", 1.5, "fallback-actor"),
        # Exit event fires, but despawn_on_exit=false keeps the decal visible.
        trigger_object("exit-keep-trigger", 4.5, {
            "size": [1.8, 1.8], "color": [1.0, 1.0, 1.0, 1.0],
            "lifetime": 10.0, "fade": False, "texture": "decal-soot",
        }, False, {"actor": "keep-actor", "enable": [], "disable": ["keep-actor"]}),
        collider_object("exit-keep-collider", 4.5, "keep-actor"),
    ]
    write_project(directory, "Browser Decal Triggers", assets, objects)


def write_budget_projects() -> None:
    over = DECALS / "browser-decals-over-budget-project"
    textures = over / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    assets = []
    objects = [camera_object()]
    for index in range(65):
        asset = f"decal-key-{index:02}"
        source = f"textures/tex-{index:02}.png"
        write_png(textures / f"tex-{index:02}.png", 1, 1,
                  solid_rows(1, 1, (40 + index * 3, 60, 200 - index, 255)))
        assets.append({"asset": asset, "source": source})
        x = -5.0 + (index % 13) * 0.8
        y = 2.4 - (index // 13) * 0.8
        objects.append(decal(f"budget-{index:02}", f"Budget {index}", x, y, 0.6,
                             [1.0, 1.0, 1.0, 1.0], asset))
    write_project(over, "Browser Decal Over Budget", assets, objects)

    byte = DECALS / "browser-decals-byte-budget-project"
    textures = byte / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    # Each 4096x2048 RGBA mip chain is 44,739,244 bytes; together they exceed
    # the 64 MiB scene budget after the first texture uploads.
    write_png(textures / "big-a.png", 4096, 2048, solid_rows(4096, 2048, (220, 40, 40, 255)))
    write_png(textures / "big-b.png", 4096, 2048, solid_rows(4096, 2048, (40, 60, 220, 255)))
    write_project(
        byte,
        "Browser Decal Byte Budget",
        [
            {"asset": "decal-big-a", "source": "textures/big-a.png"},
            {"asset": "decal-big-b", "source": "textures/big-b.png"},
        ],
        [
            camera_object(),
            decal("big-a", "Big A", -1.5, 0.0, 2.0, [1.0, 1.0, 1.0, 1.0], "decal-big-a"),
            decal("big-b", "Big B", 1.5, 0.0, 2.0, [1.0, 1.0, 1.0, 1.0], "decal-big-b"),
        ],
    )


def write_walk_project() -> None:
    """Character walks through three trigger stations; exit despawns via movement."""
    directory = DECALS / "browser-decals-walk-project"
    textures = directory / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    write_png(textures / "soot.png", 8, 8, solid((255, 0, 255, 255)))
    write_png(textures / "trigger.png", 8, 8, solid((0, 255, 255, 255)))
    assets = [
        {"asset": "decal-trigger", "source": "textures/trigger.png"},
        {"asset": "decal-soot", "source": "textures/soot.png"},
    ]

    # Layers: floor layer 1, actor layer 2, trigger layer 4. Triggers see only
    # the actor; the actor walks on the floor; the floor cannot enter triggers.
    floor_layers = {"membership": 1, "mask": 2}
    actor_layers = {"membership": 2, "mask": 5}
    trigger_layers = {"membership": 4, "mask": 2}

    def walk_trigger(identifier: str, x: float, y: float, decal_component: dict,
                     despawn: bool) -> dict:
        return {
            "id": identifier,
            "parent": None,
            "name": identifier,
            "active": True,
            "translation": [x, y, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.box-trigger.v1": {"half_extents": [0.7, 0.6, 0.6]},
                "game.trigger-decal-3d.v1": {
                    "decal": decal_component,
                    "despawn_on_exit": despawn,
                },
                "game.collision-layers.v1": trigger_layers,
            },
        }

    objects = [
        camera_object(),
        {
            "id": "floor",
            "parent": None,
            "name": "Floor",
            "active": True,
            "translation": [0.0, -0.1, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.box.v1": {"half_extents": [6.0, 0.1, 2.0]},
                "game.collision-layers.v1": floor_layers,
            },
        },
        {
            "id": "player",
            "parent": None,
            "name": "Player",
            "active": True,
            "translation": [-4.0, 0.4, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.character.v1": {
                    "half_extents": [0.25, 0.4, 0.25],
                    "speed": 3.0,
                    "gravity": -14.0,
                    "jump_speed": 5.0,
                },
                "game.collision-layers.v1": actor_layers,
            },
        },
        # First station: two triggers at the same X, separated in Y; the blue
        # untextured decal expires while the player pauses inside, then both
        # exit-remove when the player walks on.
        walk_trigger("walk-fade-trigger", -2.5, 0.2, {
            "size": [0.65, 0.65], "color": [0.25, 0.5, 1.0, 1.0],
            "lifetime": 0.5, "fade": True,
        }, True),
        walk_trigger("walk-textured-trigger", -2.5, 0.9, {
            "size": [0.65, 0.65], "color": [1.0, 1.0, 1.0, 1.0],
            "lifetime": 10.0, "fade": True, "texture": "decal-trigger",
        }, True),
        # Second station: untextured yellow exit decal.
        walk_trigger("walk-untextured-trigger", 0.0, 0.5, {
            "size": [0.9, 0.9], "color": [1.0, 1.0, 0.0, 1.0],
            "lifetime": 10.0, "fade": True,
        }, True),
        # Third station: despawn_on_exit=false keeps the magenta decal after the
        # player has walked out.
        walk_trigger("walk-keep-trigger", 2.5, 0.5, {
            "size": [0.9, 0.9], "color": [1.0, 1.0, 1.0, 1.0],
            "lifetime": 10.0, "fade": False, "texture": "decal-soot",
        }, False),
    ]
    write_project(directory, "Browser Decal Walk", assets, objects)


def main() -> None:
    write_basic_project()
    write_exit_project()
    write_budget_projects()
    write_walk_project()


if __name__ == "__main__":
    main()
