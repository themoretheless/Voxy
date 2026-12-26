#!/usr/bin/env python3
"""Exercise generated levels on real OBJ and GLB content in both browser backends.

Use a new output folder, a native Voxy editor and a matching local web/pkg.
"""
import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import shutil
import subprocess

from check_scene_lod_parts import panels
from check_scene_visibility import torus
from test_web_vmodel import WEB, EXPECTED_BACKENDS, browser, discover_browser, serve_project


def fixture(root, editor):
    project = root / "project"
    project.mkdir()
    (project / "ring.obj").write_text("\n".join(torus()) + "\n", encoding="ascii")
    (project / "panels.glb").write_bytes(panels([(0, 0, 0), (1, 0, 0)]))

    def dump(filename, **data):
        (project / filename).write_text(json.dumps(dict(version=1, **data)), encoding="utf-8")

    dump("project.voxy", name="Distance", asset_manifest="assets.json",
         startup_scene="main.scene.json")
    dump("assets.json", assets=[dict(asset="mesh", source="ring.obj"),
                                dict(asset="panels", source="panels.glb")])
    objects = []

    def add(name, components, position, size):
        objects.append(dict(id=name, name=name, parent=None, active=True, translation=position,
                            rotation=[0, 0, 0, 1], scale=[size]*3, components=components))

    camera = dict(legacy=False, perspective=True, target=[0]*3, yaw=0, pitch=0, distance=9)
    add("camera", {"editor.camera.v1": camera}, [0]*3, 1)
    # Use the project-vmodel.mjs fixed camera and naming conventions.
    # Neither asset has an authored certificate in this package.
    for view, z, x in [("near", 0, 2.7), ("far", -170, 8)]:
        add("vmodel-" + view, {"editor.model.v1": "mesh",
                              "editor.material.v1": dict(lit=False, tint=[1, .2, .15, 1])},
            [-x, 0, z], 1.8)
        add("panel-" + view, {"editor.model.v1": "panels", "editor.model-part.v1": dict(node=0)},
            [x, 0, z], 3)
    add("outside", {"editor.model.v1": "mesh"}, [300, 10, -60], 2)
    add("cutout", {"editor.model.v1": "panels", "editor.model-part.v1": dict(node=1)},
        [0, -14, -170], 5)
    dump("main.scene.json", objects=objects)
    package = root / "distance.vpak"
    subprocess.run([editor, "--build-project", project / "project.voxy", package], check=True)
    return package


def capture(args, name, package, url, mode="static"):
    folder = package.parent / name
    folder.mkdir()
    report = folder / "state.json"
    with browser(discover_browser(args.browser), folder / "browser.log") as port:
        subprocess.run(["node", WEB / "tests/project-vmodel.mjs", port, f"{url}?backend={name}",
                        package, report, folder / "camera.png", mode], check=True, timeout=90,
                       env=dict(os.environ, VOXY_TEST_VISIBILITY="1"))
    state = json.loads(report.read_bytes())
    if state["backend"] != EXPECTED_BACKENDS[name]:
        raise SystemExit(f"unexpected backend: {report}")
    return state, report


def run(args, name, package, url):
    state, report = capture(args, name, package, url)
    items = {item["object"]: item for item in state["lod"]["instances"]}
    if state["visibility"]["view"]["outside"] != 1 or "cutout" in items:
        raise SystemExit(f"unexpected backend or alpha selection: {report}")
    if items["outside"]["desired"] is not None or items["outside"]["selected"] is not None:
        raise SystemExit(f"requested levels outside the camera: {report}")
    start, farthest, returned = state["visibility"]["zoom"]
    if (start["outside"] != 1 or farthest["outside"] != 0 or returned != start
            or any(farthest["levels"][name] in (0, None)
                   for name in ("outside", "panel-near", "vmodel-near"))):
        raise SystemExit(f"bad wheel zoom, re-entry or detail recovery: {report}")
    for stem in ("vmodel-", "panel-"):
        near, far = (items[stem + view] for view in ("near", "far"))
        if not (near["generated"] and near["selected"] == 0 and far["generated"]
                and far["selected"] == far["desired"] and far["selected"] > 0
                and far["resident"][far["selected"]]):
            raise SystemExit(f"incorrect selection: {report}")
        print(name, stem, near["selected"], "->", far["selected"])


def moving(args, mode):
    src = WEB.parent / "docs/engine-status-2026-12-12/vmodel" / mode / "project"
    folder = args.output / mode
    project = folder / "project"
    shutil.copytree(src, project)
    scene = project / "main.scene.json"
    doc = json.loads(scene.read_bytes())
    objects = doc["objects"]
    by_id = {o["id"]: o for o in objects}
    camera = by_id["camera"]["components"]["editor.camera.v1"]
    camera.update(yaw=0, pitch=0, distance=8)
    sun = by_id["sun"]["components"]["editor.directional-shadow.v1"]
    sun.update(extent=[48, 48, 48])
    for i, x in enumerate((10, -10, 500)):
        obj = deepcopy(by_id["vmodel-far"])
        obj.update(id=f"fringe-{i}", name=f"Fringe {i}", translation=[x, -.3, 0])
        obj["components"]["editor.opaque-shadow-caster.v1"] = dict(enabled=i != 1)
        objects.append(obj)
    scene.write_text(json.dumps(doc), encoding="utf-8")
    package = folder / "motion.vpak"
    subprocess.run([args.editor, "--build-project", project / "project.voxy", package], check=True)
    with serve_project(args.pkg, package) as url:
        for name in EXPECTED_BACKENDS:
            state, report = capture(args, name, package, url, mode)
            first = state["visibility"]
            views = [first, *first["resized"]]
            dispatches = [v["gpu_skin_dispatches"] for v in views]
            bakes = [v["cpu_base_bakes"] for v in views]
            skipped = [v["skipped_before_deformation"] for v in views]
            culled = [v["view"]["outside"] for v in views]
            shadows = [v["shadow_parts"] for v in views]
            pose_work = [3, 1, 0, 0]
            print(name, mode, "outside", culled, "shadows", shadows, "compute", dispatches,
                  "CPU", bakes)
            if (culled != [3, 1, 1, 3] or shadows != [3]*4 or not state["poseMoved"]
                    or skipped != [2, 1, 1, 2]
                    or bakes != (pose_work if name == "webgl" else [0]*4)
                    or dispatches != (pose_work if name == "webgpu" else [0]*4)):
                raise SystemExit(f"bad animation, same-tick resize or off-camera caster: {report}")
            for item in state["lodFirst"]["instances"]:
                if item["object"] in ("fringe-1", "fringe-2") and (
                    item["desired"] is not None or item["selected"] is not None
                ):
                    raise SystemExit(f"requested animated levels outside both views: {report}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--editor", type=Path, default=Path("target/release/voxy_editor"))
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    package = fixture(args.output, args.editor)
    with serve_project(args.pkg, package) as url:
        for name in EXPECTED_BACKENDS:
            run(args, name, package, url)
    for mode in ("skinned", "morph-lod"):
        moving(args, mode)


if __name__ == "__main__":
    main()
