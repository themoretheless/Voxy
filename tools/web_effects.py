#!/usr/bin/env python3
"""Build controlled rendering variants from disposable copies of the desktop projects."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def change_casters(obj):
    if isinstance(obj, list):
        return sum(map(change_casters, obj))
    if not isinstance(obj, dict):
        return 0
    count = 0
    if "editor.opaque-shadow-caster.v1" in obj:
        obj["editor.opaque-shadow-caster.v1"]["enabled"] = False
        count += 1
    return count + sum(map(change_casters, obj.values()))


def build(editor, out, project, name):
    path = out / (name + ".vpak")
    subprocess.run([editor, "--build-project", project / "project.voxy", path],
                   capture_output=True, check=True, timeout=120)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def shadows(editor, out):
    with tempfile.TemporaryDirectory() as temp:
        copy = Path(temp) / "arena"
        shutil.copytree(ROOT / "examples/reference-3d-action", copy,
                        ignore=shutil.ignore_patterns(".voxy-cache", "target"))
        scene, prefab = copy / "main.scene.json", copy / "prefabs/obstacle.prefab"
        doc = json.loads(scene.read_bytes())
        floor, = [x["components"] for x in doc["objects"] if x["id"] == "arena-floor"]
        sun, = [x["components"] for x in doc["objects"] if x["id"] == "sun"]
        shadow = sun["editor.directional-shadow.v1"]
        assert shadow["resolution"] == 1024 and shadow["filter"] == "pcf3x3"
        floor["editor.material.v1"]["lit"] = True
        report = {}
        for mode in ("direct", "shadow", "uncast"):
            shadow["enabled"] = mode != "direct"
            if mode == "uncast":
                props = json.loads(prefab.read_bytes())
                if change_casters(doc) + change_casters(props) != 3:
                    raise ValueError("unexpected number of casters")
                prefab.write_bytes(json.dumps(props).encode())
            scene.write_bytes(json.dumps(doc).encode())
            report[mode] = build(editor, out, copy, mode)
        return report


def fog(editor, out):
    with tempfile.TemporaryDirectory() as temp:
        copy = Path(temp) / "valley"
        shutil.copytree(ROOT / "examples/reference-voxel-destruction", copy,
                        ignore=shutil.ignore_patterns(".voxy-cache", "target"))
        scene = copy / "main.scene.json"
        doc = json.loads(scene.read_bytes())
        owner, = [x for x in doc["objects"] if x["id"] == "outpost-env"]
        volume = owner["components"]["scene.fog.v1"]
        if not volume["enabled"] or volume["samples"] != 24:
            raise ValueError("expected the authored valley atmosphere")
        report = {}
        for mode in ("fog", "absorb", "vacuum", "outside"):
            if mode == "absorb":
                volume["single_scattering_albedo"] = 0.0
            if mode == "vacuum":
                volume["extinction_m_inverse"] = 0.0
            if mode == "outside":
                owner["translation"] = [200., 200., 200.]
                volume.update(extinction_m_inverse=0.08, single_scattering_albedo=0.75)
            scene.write_bytes(json.dumps(doc).encode())
            report[mode] = build(editor, out, copy, mode)
        return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--editor", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    report = shadows(args.editor.resolve(), args.output.resolve())
    report.update(fog(args.editor.resolve(), args.output.resolve()))
    (args.output / "sources.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
