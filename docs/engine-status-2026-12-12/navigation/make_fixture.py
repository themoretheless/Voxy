#!/usr/bin/env python3
"""Deterministically generate the browser dynamic-navigation fixture project.

The 5x2 grid has a direct row-0 route from (0.5, 0.5) to (4.5, 0.5). Browser
E2E adds a static obstacle behind the moving NPC (progress preservation), then
moves it ahead (detour replan), moves it to the back row (direct replan) and
removes it (preserved route, goal arrival).

Usage:

  python3 docs/engine-status-2026-12-12/navigation/make_fixture.py
  target/debug/voxy_editor --build-project \\
    docs/engine-status-2026-12-12/navigation/project/project.voxy \\
    docs/engine-status-2026-12-12/navigation/browser-navigation.vpak
"""
import json
from pathlib import Path

PROJECT = Path(__file__).resolve().parent / "project"


def main() -> None:
    PROJECT.mkdir(parents=True, exist_ok=True)
    (PROJECT / "assets.json").write_text(
        json.dumps({"version": 1, "assets": []}, separators=(",", ":"), sort_keys=True)
        + "\n"
    )
    (PROJECT / "project.voxy").write_text(
        json.dumps(
            {
                "version": 1,
                "name": "Browser Navigation",
                "asset_manifest": "assets.json",
                "startup_scene": "main.scene.json",
            },
            indent=2,
        )
        + "\n"
    )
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
                    "target": [1.5, 0.2, 1.0],
                    "distance": 9.0,
                    "yaw": 0.0,
                    "pitch": 0.0,
                }
            },
        },
        {
            "id": "floor",
            "parent": None,
            "name": "Floor",
            "active": True,
            "translation": [2.5, -0.25, 1.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {"game.box.v1": {"half_extents": [2.5, 0.25, 1.0]}},
        },
        {
            "id": "npc",
            "parent": None,
            "name": "NPC",
            "active": True,
            "translation": [0.5, 0.1, 0.5],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.character.v1": {
                    "half_extents": [0.1, 0.1, 0.1],
                    "speed": 2.0,
                    "gravity": -9.8,
                    "jump_speed": 3.0,
                },
                "game.npc-destination.v1": {
                    "origin": [0.0, 0.0],
                    "cells": [5, 2],
                    "cell_size": 1.0,
                    "floor_y": [-0.1, 0.2],
                    "max_step_height": 0.02,
                    "max_slope_tan": 0.6,
                    "min_clearance": 0.4,
                    "goal": [4.5, 0.5],
                },
            },
        },
    ]
    (PROJECT / "main.scene.json").write_text(
        json.dumps({"version": 1, "objects": objects}, indent=2) + "\n"
    )


if __name__ == "__main__":
    main()
