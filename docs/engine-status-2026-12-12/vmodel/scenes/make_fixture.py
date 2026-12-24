#!/usr/bin/env python3
"""Deterministically regenerate the multi-scene browser fixture.

Combines the committed static, skinned, textured and part LOD projects into one
package. Each scene has a button along its bottom edge that loads the next one:

    main -> dark -> static -> skinned -> textured -> parts-lod -> main

`main` and `dark` draw the same models without authored materials. The button
along the top edge of both switches the light off; `dark` starts without it, so
the two must look the same afterwards.

Usage:
  cargo build --locked -p voxy_editor --bin voxy_editor
  python3 docs/engine-status-2026-12-12/vmodel/scenes/make_fixture.py
"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
VMODEL = HERE.parent
ROOT = HERE.parents[3]
SOURCES = {
    "static": VMODEL / "project",
    "skinned": VMODEL / "skinned/project",
    "textured": VMODEL / "textured/project",
    "parts-lod": VMODEL / "parts-lod/project",
}
ORDER = ["main", "dark", *SOURCES]


def node(name, components, active=True):
    return {
        "id": name, "parent": None, "name": name, "active": active,
        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0], "components": components,
    }


def bar(name, top, action, **components):
    return node(name, {"game.ui-element.v1": {
        "origin": [0.0, top], "size": [1.0, 0.04], "color": [0.1, 0.1, 0.1, 1.0],
        "layer": 90, "enabled": True, "action": action,
    }, **components})


def write(path, value):
    path.write_text(json.dumps(value, separators=(",", ":")) + "\n")


def lit_scene(textured, sun):
    """The textured models without materials, and a light that can go out."""
    objects = json.loads(json.dumps(textured))
    for item in objects:
        item["components"].pop("editor.material.v1", None)
        if item["id"] == "sun":
            item["active"] = sun
            item["components"]["game.group.v1"] = "sun"
    objects.append(bar("switch", 0.0, "voxy.scene.switch",
                       **{"game.switch.v1": {"disable": ["sun"]}}))
    return objects


def make_project(folder):
    assets, scenes = [], {}
    for name, source in SOURCES.items():
        shutil.copytree(source, folder / name, ignore=shutil.ignore_patterns(
            "main.scene.json", "assets.json", "project.voxy", "*.indices"))
        for asset in json.loads((source / "assets.json").read_text())["assets"]:
            assets.append({"asset": f"{name}-{asset['asset']}",
                           "source": f"{name}/{asset['source']}"})
        objects = json.loads((source / "main.scene.json").read_text())["objects"]
        for item in objects:
            model = item["components"].get("editor.model.v1")
            if model:
                item["components"]["editor.model.v1"] = f"{name}-{model}"
        scenes[name] = objects
    scenes["main"] = lit_scene(scenes["textured"], True)
    scenes["dark"] = lit_scene(scenes["textured"], False)
    for index, name in enumerate(ORDER):
        following = ORDER[(index + 1) % len(ORDER)]
        scenes[name].append(bar("next", 0.96, f"voxy.scene.load:{following}.scene.json"))
        write(folder / f"{name}.scene.json", {"version": 1, "objects": scenes[name]})
    write(folder / "assets.json", {"version": 1, "assets": assets})
    write(folder / "project.voxy", {
        "version": 1, "name": "Browser Scenes", "asset_manifest": "assets.json",
        "startup_scene": "main.scene.json",
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--editor", type=Path, default=ROOT / "target/debug/voxy_editor")
    parser.add_argument("--output", type=Path, default=HERE / "browser-scenes.vpak")
    args = parser.parse_args()
    if not args.editor.is_file():
        raise SystemExit(f"build {args.editor} first")
    with tempfile.TemporaryDirectory() as temp:
        project = Path(temp) / "project"
        project.mkdir()
        make_project(project)
        package = Path(temp) / "scenes.vpak"  # the packager never overwrites
        subprocess.run([str(args.editor.resolve()), "--build-project", str(project),
                        str(package)], check=True)
        shutil.copyfile(package, args.output)


if __name__ == "__main__":
    main()
