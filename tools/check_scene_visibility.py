#!/usr/bin/env python3
"""Exercise an actual Voxy orbit, zoom and return. Timed mode needs GPU timestamps.

Build with cargo build --release -p voxy_native_player --example visibility_sweep.
Use a NEW output directory. Captures never overwrite a project or previous run.
"""
import argparse
import json
import math
import os
from pathlib import Path
from statistics import median
import subprocess
import struct
from typing import NamedTuple
import zlib


class VisualTolerance(NamedTuple):
    mean_error: float
    changed_fraction: float


# Fixed before visual inspection: near/return use exact base geometry. Only the
# far adaptive frame gets a bounded approximation budget.
NEAR_TOLERANCE = VisualTolerance(mean_error=0, changed_fraction=0)
FAR_TOLERANCE = VisualTolerance(mean_error=12, changed_fraction=0.20)
CHANGE_THRESHOLD = 32
MIN_CONTROL_PIXELS = 256


def torus(rings=64, steps=32):
    yield "s 1"
    for i in range(rings):
        x = i * math.tau / rings
        for j in range(steps):
            y = j * math.tau / steps
            r = 0.7 + 0.25 * math.cos(y)
            yield f"v {r * math.sin(x):.7f} {r * math.cos(x):.7f} {0.25 * math.sin(y):.7f}"

    def index(i, j):
        return 1 + (i % rings) * steps + j % steps

    for i in range(rings):
        for j in range(steps):
            a, b = index(i, j), index(i + 1, j)
            c, d = index(i + 1, j + 1), index(i, j + 1)
            yield f"f {a} {d} {b}"
            yield f"f {b} {d} {c}"


def fixture(root):
    root.mkdir()

    def dump(filename, **data):
        (root / filename).write_text(json.dumps(dict(version=1, **data)), encoding="utf-8")

    dump("project.voxy", name="Visibility", asset_manifest="assets.json",
         startup_scene="main.scene.json")
    (root / "wall.obj").write_text(
        "v -0.5 -0.5 0\nv 0.5 -0.5 0\nv 0.5 0.5 0\nv -0.5 0.5 0\nf 1 2 3\nf 1 3 4\n",
        encoding="ascii")
    (root / "ring.obj").write_text("\n".join(torus()), encoding="ascii")
    dump("assets.json", assets=[dict(asset=i, source=i + ".obj") for i in ("ring", "wall")])
    objects = []

    def add(name, parts, xyz=(0, 0, 0), scale=(1, 1, 1), turn=0):
        objects.append(dict(id=name, name=name, parent=None, active=True, translation=xyz,
                            rotation=[0, math.sin(turn/2), 0, math.cos(turn/2)],
                            scale=scale, components=parts))

    def mesh(name, asset, xyz, scale, color, turn=0):
        add(name, {"editor.model.v1": asset,
                   "editor.material.v1": dict(lit=asset == "ring", tint=[*color, 1])},
            xyz, scale, turn)

    camera = dict(legacy=False, perspective=True, target=[0, 0, 0], yaw=0,
                  pitch=0.04, distance=9)
    add("camera", {"editor.camera.v1": camera})
    add("sun", {"editor.light.v1": dict(direction=[-0.37, 0.64, 0.59], intensity=1.15)})
    mesh("left", "wall", [-4, 0, 1.5], [6.5, 6, 1], (0.055, 0.1, 0.17))
    mesh("right", "wall", [4, 0, 1.5], [6.5, 6, 1], (0.055, 0.1, 0.17))
    mesh("front", "ring", [-1.1, 0.7, 3.15], [1.24] * 3, (0.95, 0.23, 0.05), 0.4)
    mesh("detail", "ring", [1.9, -0.6, 2.56], [0.87] * 3, (0.25, 0.89, 0.64), -0.4)
    colors = [(0.3, 0.61, 0.95), (0.9, 0.72, 0.21), (0.14, 0.76, 0.67)]
    for i in range(-20, 21):
        for j in range(-5, 6):
            xyz = [1.03 * i, 1.03 * j, -0.4 * ((i + j) % 4)]
            mesh(f"ring-{len(objects)}", "ring", xyz, [0.48] * 3,
                 colors[(i + j) % 3], math.sin(i + j) * 0.47)
    dump("main.scene.json", objects=objects)


def check(ok, message):
    if not ok:
        raise SystemExit(message)


def read_png(path):
    """Decode the renderer's non-interlaced RGBA8 PNG using only the stdlib."""
    data = path.read_bytes()
    check(data.startswith(b"\x89PNG\r\n\x1a\n"), f"{path}: invalid PNG signature")
    offset = 8
    header = None
    compressed = bytearray()
    while offset < len(data):
        check(offset + 12 <= len(data), f"{path}: truncated PNG chunk")
        size = struct.unpack_from(">I", data, offset)[0]
        kind = data[offset + 4:offset + 8]
        end = offset + 12 + size
        check(end <= len(data), f"{path}: truncated {kind!r} chunk")
        payload = data[offset + 8:offset + 8 + size]
        crc = struct.unpack_from(">I", data, offset + 8 + size)[0]
        check(zlib.crc32(kind + payload) == crc, f"{path}: corrupt {kind!r} chunk")
        if kind == b"IHDR":
            check(size == 13, f"{path}: invalid IHDR")
            header = struct.unpack(">IIBBBBB", payload)
        elif kind == b"IDAT":
            compressed.extend(payload)
        offset = end
        if kind == b"IEND":
            break
    check(header is not None, f"{path}: missing IHDR")
    width, height, depth, color, compression, filtering, interlace = header
    check((depth, color, compression, filtering, interlace) == (8, 6, 0, 0, 0),
          f"{path}: expected non-interlaced RGBA8")
    raw = zlib.decompress(compressed)
    stride = width * 4
    check(len(raw) == height * (stride + 1), f"{path}: wrong decoded size")
    rgba = bytearray(height * stride)
    for y in range(height):
        source = y * (stride + 1)
        mode = raw[source]
        check(mode <= 4, f"{path}: unsupported PNG filter {mode}")
        previous = (y - 1) * stride
        current = y * stride
        for x in range(stride):
            left = rgba[current + x - 4] if x >= 4 else 0
            above = rgba[previous + x] if y else 0
            upper_left = rgba[previous + x - 4] if y and x >= 4 else 0
            value = raw[source + 1 + x]
            if mode == 1:
                value += left
            elif mode == 2:
                value += above
            elif mode == 3:
                value += (left + above) // 2
            elif mode == 4:
                estimate = left + above - upper_left
                distances = (abs(estimate - left), abs(estimate - above),
                             abs(estimate - upper_left))
                value += (left, above, upper_left)[distances.index(min(distances))]
            rgba[current + x] = value & 255
    return (width, height), bytes(rgba)


def validate_control_region(size, rgba, label):
    width, height = size
    check(len(rgba) == width * height * 4, f"{label}: wrong RGBA size")
    visible = 0
    for y in range(height // 4, height * 3 // 4):
        for x in range(width // 4, width * 3 // 4):
            offset = (y * width + x) * 4
            pixel = rgba[offset:offset + 4]
            if pixel[3] and max(pixel[:3]) > 24:
                visible += 1
    check(visible >= MIN_CONTROL_PIXELS,
          f"{label}: empty control region ({visible} visible pixels)")


def validate_adaptive(reference, adaptive, size, tolerance, label):
    """Reject blank and wrong-LOD images; culling equality is checked separately."""
    validate_control_region(size, reference, label + " original")
    validate_control_region(size, adaptive, label + " adaptive")
    check(len(reference) == len(adaptive), f"{label}: different image sizes")
    error = 0
    changed = 0
    pixels = len(reference) // 4
    for offset in range(0, len(reference), 4):
        delta = max(abs(reference[offset + channel] - adaptive[offset + channel])
                    for channel in range(3))
        error += delta
        changed += delta > CHANGE_THRESHOLD
    mean = error / pixels
    fraction = changed / pixels
    check(mean <= tolerance.mean_error and fraction <= tolerance.changed_fraction,
          f"{label}: adaptive visual regression, mean={mean:.3f}, "
          f"changed={fraction:.3%} (limits {tolerance.mean_error:.3f}, "
          f"{tolerance.changed_fraction:.3%})")
    return mean, fraction


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/release/examples/visibility_sweep"))
    parser.add_argument("--timed", action="store_true", help="time without PNG reads, forward and reverse runs")
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True)
    fixture(out / "project")

    def run(name, visibility, auto):
        env = dict(os.environ, VOXY_VISIBILITY=visibility,
                   VOXY_AUTO_LOD=auto, VOXY_LOD_PIXELS="1")
        env.pop("VOXY_GPU_GEOMETRY_BUDGET_BYTES", None)
        cmd = [args.binary, out / "project", out / name]
        subprocess.run(cmd + (["--timed"] if args.timed else []), env=env, check=True)
        result = json.loads((out / name / "sweep.json").read_text(encoding="utf-8"))
        adapter = result["adapter"]
        print(f"{name}: adapter={adapter['name']} "
              f"({adapter['backend']}, {adapter['device_type']})")
        if args.timed:
            print(f"{name}: {result['ms_per_frame']:.3f} ms/frame, "
                  f"GPU p50 {median(result['gpu_ms']):.3f} ms (offscreen)")
        return result["samples"]

    full = run("original", "off", "off")
    culled = run("culled", "full", "off")
    lod = run("adaptive", "full", "on")
    if args.timed:
        run("adaptive2", "full", "on")
        run("culled2", "full", "off")
        run("original2", "off", "off")
    check(len(lod) == (361 if args.timed else 73), "unexpected sweep length")
    for i, (a, b, c) in enumerate(zip(full, culled, lod, strict=True)):
        for key in ("yaw", "distance"):
            check(a[key] == b[key] == c[key], f"frame {i}: different cameras")
        orig, plain, auto = (x["view"] for x in (a, b, c))
        source = 453 * 4096 + 4
        check(orig["triangles_submitted"] == source, f"frame {i}: invalid baseline")
        check(plain["triangles_submitted"] + plain["culled_triangles"] == source,
              f"frame {i}: culling mismatch")
        check(auto["tested"] == 455 and
              0 < auto["triangles_submitted"] <= source - auto["culled_triangles"],
              f"frame {i}: invalid counts")
        if not args.timed:
            png = f"{i:03}.png"
            check((out / "original" / png).read_bytes() == (out / "culled" / png).read_bytes(),
                  f"{png}: culling changed pixels")
            original_image = read_png(out / "original" / png)
            adaptive_image = read_png(out / "adaptive" / png)
            check(original_image[0] == adaptive_image[0], f"{png}: different dimensions")
            for label, (_, pixels) in (("original", original_image),
                                       ("adaptive", adaptive_image)):
                validate_control_region(original_image[0], pixels, f"{png} {label}")
            if i in (0, len(lod) // 2, len(lod) - 1):
                tolerance = (FAR_TOLERANCE if i == len(lod) // 2 else NEAR_TOLERANCE)
                validate_adaptive(original_image[1], adaptive_image[1], original_image[0],
                                  tolerance, f"{png} adaptive")
    for index in (0, -1):
        near = lod[index]["view"]
        check(near["occluded"] > 0 and near["outside"] > 0, "no doorway rejection")
        check(near["triangles_submitted"] == source - near["culled_triangles"],
              "near-camera detail lost")
    far = lod[len(lod) // 2]
    check(far["distance"] > 170 and far["view"]["triangles_submitted"] < source / 2,
          "far detail did not decrease")
    print(f"{len(lod)} states / mode, {source} triangles, "
          f"{near['triangles_submitted']} near, {far['view']['triangles_submitted']} far")


if __name__ == "__main__":
    main()
