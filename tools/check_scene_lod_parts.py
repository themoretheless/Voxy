#!/usr/bin/env python3
"""Test raw textured glTF primitives through the real standalone project loader.

Build voxy_player from voxy_app first. Optionally run editor Play as well.
Only Python's standard library is needed.
A new directory holds the projects, camera-matched PNGs and renderer reports.
"""
import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import zlib


def tile(mask):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data +
                struct.pack(">I", zlib.crc32(kind + data)))

    def pixel(x, y):
        alt = (x // 8 + y // 8) % 2
        rgb = (50, 192, 165) if alt else (32, 64, 108)
        if mask:
            rgb = (248, 113, 47) if alt else (238, 186, 69)
        return bytes((*rgb, 0 if mask and (x-32)**2 + (y-32)**2 < 405 else 255))

    rows = b"".join(b"\0" + b"".join(pixel(x, y) for x in range(64)) for y in range(64))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 6, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def panels(nodes, n=48):
    data = bytearray()
    views = []

    def append(block):
        data.extend(bytes(-len(data) % 4))
        views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(block)))
        data.extend(block)
        return len(views) - 1

    vertices = [(x/n, y/n) for y in range(n+1) for x in range(n+1)]
    pos = append(b"".join(struct.pack("<3f", x-.5, y-.5, 0.) for x, y in vertices))
    tex = append(b"".join(struct.pack("<2f", 1.-x, y) for x, y in vertices))
    triangles = bytearray()
    for y in range(n):
        for x in range(n):
            a = y*(n+1) + x
            b = a+n+1
            triangles.extend(struct.pack("<6H", a, a+1, b, b, a+1, b+1))
    faces = append(triangles)
    images = [dict(bufferView=append(tile(mask)), mimeType="image/png") for mask in [False, True]]
    spec = dict(
        asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=list(range(len(nodes))))],
        nodes=[dict(mesh=mesh, translation=[x, 0, z], scale=[4]*3) for mesh, x, z in nodes],
        meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1),
                                     indices=2, material=i)]) for i in range(2)],
        materials=[dict(pbrMetallicRoughness=dict(baseColorTexture=dict(index=i)),
                        alphaMode=mode) for i, mode in enumerate(["OPAQUE", "BLEND"])],
        images=images, textures=[dict(source=0), dict(source=1)],
        buffers=[dict(byteLength=len(data))], bufferViews=views,
        accessors=[dict(bufferView=pos, componentType=5126, count=len(vertices),
                        type="VEC3", min=[-.5, -.5, 0], max=[.5, .5, 0]),
                   dict(bufferView=tex, componentType=5126, count=len(vertices), type="VEC2"),
                   dict(bufferView=faces, componentType=5123, count=6*n*n, type="SCALAR")])
    header = json.dumps(spec).encode()
    header += b" " * (-len(header) % 4)
    data.extend(bytes(-len(data) % 4))
    return (struct.pack("<4sIII4s", b"glTF", 2, 28+len(header)+len(data), len(header), b"JSON") +
            header + struct.pack("<I4s", len(data), b"BIN\0") + data)


def project(path, nodes, n=48):
    path.mkdir()
    (path / "parts.glb").write_bytes(panels(nodes, n))

    def dump(filename, **data):
        (path / filename).write_text(json.dumps(dict(version=1, **data)), encoding="utf-8")

    dump("project.voxy", name="Panels", asset_manifest="assets.json", startup_scene="main.scene.json")
    dump("assets.json", assets=[dict(asset="panels", source="parts.glb")])

    def component(name, parts):
        return dict(id=name, name=name, parent=None, active=True, translation=[0]*3,
                    rotation=[0, 0, 0, 1], scale=[1]*3, components=parts)

    camera = dict(legacy=False, perspective=True, target=[0]*3, yaw=0, pitch=0, distance=9)
    dump("main.scene.json", objects=[
        component("camera", {"editor.camera.v1": camera}),
        component("panels", {"editor.model.v1": "panels",
                             "editor.material.v1": dict(lit=False, tint=[1]*4)})])


def editor_replay(binary, out, near_faces, far_faces):
    replay = out / "replay.json"
    replay.write_text(json.dumps(dict(version=1, viewport=[1280, 720], ticks=6,
                                      watch=["panels"], samples=[0, 3, 6])), encoding="utf-8")
    for name in ("group", "swapped"):
        for lod in ("off", "on"):
            base = out / name / ("editor-" + lod)
            env = dict(os.environ, VOXY_AUTO_LOD=lod, VOXY_VISIBILITY="full",
                       VOXY_LOD_TRACE="1", VOXY_LOD_PIXELS="1",
                       VOXY_GPU_GEOMETRY_BUDGET_BYTES=str(1 << 28))
            with base.with_suffix(".log").open("w") as log:
                subprocess.run([binary, "--project", out / name, "--replay", replay,
                                "--frame-report", base.with_suffix(".json"),
                                "--frame-png", base.with_suffix(".png")],
                               check=True, env=env, stdout=log, stderr=log)
            report = json.loads(base.with_suffix(".json").read_text())
            trace = base.with_suffix(".log").read_text()
            if not (report["authoring_restored"] and report["editor_play"]
                    and report["ticks"] == 6 and "tested: 4, outside: 1" in trace):
                raise SystemExit(f"{name}: editor failed replay or culling")
            levels = dict(re.findall(r"LOD PART view=0 asset=panels part=(\d+) .*?triangles=(\d+)",
                                     trace))
            if lod == "off" and levels:
                raise SystemExit(f"{name}: editor ignored disabled automatic LOD")
            if lod == "on":
                expected = [near_faces, far_faces]
                if name == "swapped":
                    expected.reverse()
                # Only the two visible opaque nodes may receive generated LODs.
                if levels != {str(i): str(n) for i, n in enumerate(expected)}:
                    raise SystemExit(f"{name}: wrong editor levels {levels} vs {expected}")
    for lod in ("off", "on"):
        images = [(out / name / f"editor-{lod}.png").read_bytes() for name in ("group", "swapped")]
        if images[0] != images[1]:
            raise SystemExit(f"editor: node order affected coverage with auto LOD {lod}")
    print("PASS: editor Play matches player selections, replay restored")


def clipped_levels(binary, out):
    """Compare identical selected levels with and without range culling."""
    root = out / "edge"
    project(root, [(0, 0, 0)], n=144)
    scene = root / "main.scene.json"
    document = json.loads(scene.read_text())
    levels = set()
    # Both the fine and generated levels extend past the top edge.
    for height, pixels in [(3, 1), (4, 1), (5, 1), (5, 2), (5, 4), (5.5, 1), (6, 1)]:
        document["objects"][-1]["translation"][1] = height
        scene.write_text(json.dumps(document), encoding="utf-8")
        images = []
        counts = []
        for mode in ("off", "full"):
            env = dict(os.environ, VOXY_AUTO_LOD="on", VOXY_VISIBILITY=mode,
                       VOXY_LOD_PIXELS=str(pixels), VOXY_GPU_GEOMETRY_BUDGET_BYTES=str(1 << 28))
            stem = root / f"clip-{height}-{pixels}-{mode}"
            report, image = Path(str(stem)+".json"), Path(str(stem)+".png")
            subprocess.run([binary, root, "--width", "1024", "--height", "576",
                            "--warmup", "1", "--frames", "3", "--offscreen-report", report,
                            "--frame-png", image], check=True, env=env)
            view = json.loads(report.read_text())["last_model_views"][0]
            images.append(image.read_bytes())
            counts.append((view["triangles_after_lod"], view["triangles_submitted"]))
        (fine, submitted), (chosen, culled) = counts
        if fine != submitted or fine != chosen or not 0 < culled <= chosen or images[0] != images[1]:
            raise SystemExit(f"edge at {height}, {pixels} px changed coverage or LOD: {counts}")
        if chosen > culled:
            levels.add(chosen)
    if len(levels) < 3:
        raise SystemExit(f"range culling failed to exercise three distinct levels: {levels}")
    print("PASS: identical clipped coverage at levels", sorted(levels))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/release/voxy_player"))
    parser.add_argument("--editor", type=Path, help="also exercise this voxy_editor executable")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    counts = {}
    near, far, hole, outside = (0, -4, 0), (0, 0, -45), (1, 21, -45), (0, 150, 0)
    cases = {"near": [near], "far": [far], "hole": [hole],
             "group": [near, far, hole, outside], "swapped": [far, near, hole, outside]}
    for name, nodes in cases.items():
        root = args.out / name
        project(root, nodes)
        for variant, lod, budget in [("base", "off", 0), ("limited", "on", 0),
                                      ("auto", "on", 1 << 28)]:
            env = dict(os.environ, VOXY_AUTO_LOD=lod, VOXY_VISIBILITY="full",
                       VOXY_LOD_PIXELS="1", VOXY_GPU_GEOMETRY_BUDGET_BYTES=str(budget))
            report = root / (variant+".json")
            image = root / (variant+".png")
            subprocess.run([args.binary, root, "--width", "1280", "--height", "720",
                            "--warmup", "4", "--frames", "8", "--offscreen-report", report,
                            "--frame-png", image], check=True, env=env)
            view = json.loads(report.read_text())["last_model_views"][0]
            counts[name, variant] = view["triangles_submitted"]
            if view["tested"] != len(nodes) or view["outside"] != int(outside in nodes):
                raise SystemExit(f"{name}: wrong visible parts {view}")
            if variant == "limited" or name in ("near", "hole"):
                if image.read_bytes() != (root / "base.png").read_bytes():
                    raise SystemExit(f"{name}: unexpected change with {variant}")
        print(name, counts[name, "base"], "->", counts[name, "auto"])
    if not 0 < counts["far", "auto"] < counts["far", "base"]:
        raise SystemExit("far panel retained full detail")
    total = sum(counts[key, "auto"] for key in ("near", "far", "hole"))
    for key in ("group", "swapped"):
        if counts[key, "auto"] != total:
            raise SystemExit("history or budget interfered between nodes")
    if (args.out/"group/auto.png").read_bytes() != (args.out/"swapped/auto.png").read_bytes():
        raise SystemExit("node order affected coverage")
    print("PASS: independent visible parts, opacity, UV orientation and budget fallback")
    clipped_levels(args.binary, args.out)
    if args.editor:
        editor_replay(args.editor, args.out, counts["near", "auto"], counts["far", "auto"])


if __name__ == "__main__":
    main()
