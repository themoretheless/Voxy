#!/usr/bin/env python3
"""Generate the deterministic browser moving-audio fixture.

The scene has a moving CharacterBody listener, a static front source, a static
rear source (pinna front/back cue), a wall between listener and front source
(occlusion), and a reverb zone covering the starting listener position.

Usage:

  python3 docs/engine-status-2026-12-12/audio/make_fixture.py
  rm -f docs/engine-status-2026-12-12/audio/browser-audio.vpak
  target/debug/voxy_editor --build-project \
    docs/engine-status-2026-12-12/audio/browser-audio-project \
    docs/engine-status-2026-12-12/audio/browser-audio.vpak
"""
import json
import math
from pathlib import Path
import struct

AUDIO = Path(__file__).resolve().parent
PROJECT = AUDIO / "browser-audio-project"


def write_wav(path: Path) -> None:
    rate = 48_000
    frames = rate // 2
    samples = bytearray()
    for index in range(frames):
        value = int(round(
            math.sin(2.0 * math.pi * 440.0 * index / rate) * 0.35 * 32767.0))
        samples.extend(struct.pack("<h", value))
    data_size = len(samples)
    path.write_bytes(
        b"RIFF" + struct.pack("<I", 36 + data_size) + b"WAVEfmt "
        + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16)
        + b"data" + struct.pack("<I", data_size) + samples)


def main() -> None:
    (PROJECT / "audio").mkdir(parents=True, exist_ok=True)
    write_wav(PROJECT / "audio" / "tone.wav")
    (PROJECT / "project.voxy").write_text(
        json.dumps({
            "version": 1,
            "name": "Browser Audio Moving Fixture",
            "asset_manifest": "assets.json",
            "startup_scene": "main.scene.json",
        }, indent=2) + "\n", encoding="utf-8")
    (PROJECT / "assets.json").write_text(
        json.dumps({
            "version": 1,
            "assets": [
                {"asset": "tone", "source": "audio/tone.wav"},
                {"asset": "interface", "source": "fonts/axis.ttf"},
            ],
        }, indent=2) + "\n", encoding="utf-8")
    # The browser project loader needs the interface font referenced by the
    # project template; copy the repository's CC0 font when available.
    source_font = (
        AUDIO.parents[2] / "examples" / "reference-3d-action" / "fonts" / "axis.ttf")
    (PROJECT / "fonts").mkdir(parents=True, exist_ok=True)
    if source_font.is_file():
        (PROJECT / "fonts" / "axis.ttf").write_bytes(source_font.read_bytes())
    scene = {
        "version": 1,
        "objects": [
            {
                "id": "listener", "parent": None, "name": "Listener",
                "active": True, "translation": [0.0, 1.0, 6.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.character.v1": {
                        "half_extents": [0.3, 0.5, 0.3],
                        "speed": 4.0,
                        "gravity": 0.0,
                        "jump_speed": 0.0,
                    },
                    "game.audio-listener.v1": {},
                },
            },
            {
                "id": "front-source", "parent": None, "name": "Front Source",
                "active": True, "translation": [0.0, 1.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.audio-source.v1": {
                        "asset": "tone", "bus": 0, "gain": 0.8,
                        "looping": True, "spatial": True,
                        "near": 1.0, "far": 30.0,
                    },
                },
            },
            {
                "id": "rear-source", "parent": None, "name": "Rear Source",
                "active": True, "translation": [0.0, 1.0, 12.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.audio-source.v1": {
                        "asset": "tone", "bus": 0, "gain": 0.2,
                        "looping": True, "spatial": True,
                        "near": 1.0, "far": 40.0,
                    },
                },
            },
            {
                "id": "wall", "parent": None, "name": "Occluding Wall",
                "active": True, "translation": [0.0, 1.0, 3.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.box.v1": {"half_extents": [0.5, 2.0, 0.2]},
                },
            },
            {
                "id": "zone", "parent": None, "name": "Start Zone",
                "active": True, "translation": [0.0, 1.0, 6.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.audio-reverb.v1": {
                        "room_size": [4.0, 6.0, 3.0],
                        "absorption": 0.3,
                        "wet": 0.6,
                        "damping": 0.2,
                        "pre_delay": 0.01,
                        "falloff": 0.0,
                    },
                },
            },
        ],
    }
    (PROJECT / "main.scene.json").write_text(
        json.dumps(scene, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
