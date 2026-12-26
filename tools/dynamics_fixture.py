"""Small deterministic moving assembly for the native and browser game tests."""
from math import cos, pi, sin
import struct


def box(center, size):
    x, y, z = center
    a, b, c = [s/2 for s in size]
    corners = [(x+i*a, y+j*b, z+k*c) for k in (-1, 1) for j in (-1, 1) for i in (-1, 1)]
    quads = [(4, 5, 7, 6), (1, 0, 2, 3), (0, 4, 6, 2),
             (5, 1, 3, 7), (6, 7, 3, 2), (0, 1, 5, 4)]
    return corners, [(i, j, k) for a, b, c, d in quads for i, j, k in ((a, b, c), (a, c, d))], "off"


def rounded(radius, half=0.):
    # Rings on both hemispheres, with an equator at each end of the shaft.
    slices = 16
    vertices = [(0, -half-radius, 0)]
    rings = [(i, -half) for i in range(-3, 1)] + [(i, half) for i in range(0 if half else 1, 4)]
    for i, offset in rings:
        r = radius*cos(i*pi/8)
        for j in range(slices):
            a = 2*pi*j/slices
            vertices.append((r*cos(a), offset+radius*sin(i*pi/8), r*sin(a)))
    top = len(vertices)
    vertices.append((0, half+radius, 0))
    faces = []
    for j in range(slices):
        p, q = j+1, (j+1) % slices + 1
        faces.append((0, p, q))
        for _ in rings[1:]:
            faces.extend(((p, p+slices, q), (q, p+slices, q+slices)))
            p, q = p+slices, q+slices
        faces.append((p, top, q))
    return vertices, faces, "1"


def mesh(path, parts):
    lines = ["# Original Voxy integration fixture", "vt 0 0", "vt 1 0", "vt 0 1"]
    first = 1
    for vertices, faces, smoothing in parts:
        lines.append("s " + smoothing)
        lines.extend(f"v {x:.7f} {y:.7f} {z:.7f}" for x, y, z in vertices)
        lines.extend(f"f {a+first}/1 {b+first}/2 {c+first}/3" for a, b, c in faces)
        first += len(vertices)
    path.write_bytes(("\n".join(lines)+"\n").encode())


def write_assembly(project):
    objects, assets = [], []
    moving = dict(mass=1., restitution=0., friction=.45)
    weld = dict(type="fixed", relative_rotation=[0, 0, 0, 1])

    # Linear-light colours. The plate stays unlit to exercise independent receivers.
    palette = {
        "rail": (.068, .31, .48), "fork": (.075, .74, .61), "bob": (.93, .30, .045),
        "link": (.96, .70, .135), "post": (.11, .24, .38), "base": (.14, .19, .25),
        "drop": (.43, .22, .83), "plate": (.89, .32, .43),
    }

    def body(name, x, y, shape, geometry, scale=(1, 1, 1)):
        filename = name + ".obj"
        mesh(project / filename, geometry)
        assets.append(dict(asset=name, source=filename))
        components = {"editor.model.v1": name, **{"game."+k+".v1": v for k, v in shape.items()}}
        components["editor.material.v1"] = dict(tint=[*palette[name], 1.], lit=name != "plate")
        objects.append(dict(id=name, name=name, parent=None, active=True, translation=[x, y, 0],
                            scale=scale, rotation=[0, 0, 0, 1], components=components))
        return components

    def joint(target, kind, x=0., y=0., offset=0.):
        return dict(target=target, local_anchor=[0., offset, 0.], target_anchor=[x, y, 0.], kind=kind)

    origin = (0, 0, 0)
    floor = [11., .4, 2.]
    anchor = body("base", 0, -.2, {"static-body-3d": dict(size=floor)}, [box(origin, floor)])
    anchor["editor.light.v1"] = dict(direction=[-.37, .77, .55], intensity=1.06)
    anchor["editor.camera.v1"] = dict(legacy=False, perspective=True, target=[0., 2., 0.],
                                        distance=10., yaw=.18, pitch=.23)
    body("rail", -4, 4.5, {"box": dict(half_extents=[.8, .125, .4]),
                           "kinematic-body": dict(velocity_m_s=[.6, 0., 0.])},
         [box(origin, [1.6, .25, .8])], (1, 1.5, 1))
    pieces = [dict(center=[0., 0., 0.], size=[.5, 1., .5]),
              dict(center=[.8, -.2, 0.], size=[1.1, .4, .5])]
    body("fork", -4, 3, {"rigid-composite-3d": dict(parts=pieces, **moving),
                         "physics-joint": joint("rail", weld, y=-.5, offset=.375)},
         [box(**p) for p in pieces], (1.25, 2., 1))
    spring = dict(type="distance_spring", rest_length=1., stiffness=36., damping=3.)
    body("bob", .5, 1.3, {"rigid-sphere-3d": dict(radius=.4, **moving),
                         "physics-joint": joint("rail", spring, x=4.5)}, [rounded(.4)])
    body("post", 4., 2., {"static-body-3d": dict(size=[.45, 4., .45])},
         [box(origin, [.45, 4., .45])])
    hinge = dict(type="hinge", axis=[0., 0., 1.], min_angle_rad=-.5, max_angle_rad=.5)
    body("link", 3, 3.5, {"rigid-capsule-3d": dict(radius=.25, half_height=.5, **moving),
                          "physics-joint": joint("post", hinge, x=-1., y=1.5)}, [rounded(.25, .5)])
    body("drop", -1., 2.5, {"rigid-body-3d": dict(size=[.7]*3, **moving)}, [box(origin, [.7]*3)])
    body("plate", 2.3, 1.8, {"rigid-body-2d": dict(size=[.5]*2, **moving)}, [box(origin, [.5, .5, .2])])
    objects.append(dict(id="plane", name="plane", parent=None, active=True, translation=[0., -.2, 0.],
                        scale=[1]*3, rotation=[0, 0, 0, 1],
                        components={"game.static-body-2d.v1": dict(size=floor[:2])}))
    return objects, assets


def free_fall_height(tick, start, rest):
    """Constant gravity and semi-implicit Euler at 60 Hz, then the exact resting height."""
    start = struct.unpack("<f", struct.pack("<f", start))[0]
    height = max(rest, start - 9.81 * tick * (tick + 1) / (2 * 60**2))
    return struct.unpack("<f", struct.pack("<f", height))[0]


def verify_assembly(states):
    def require(ok, message):
        if not ok:
            raise ValueError(message)

    heights = []
    for state in states:
        tick = state["tick"]
        row = state["watch"]
        rail = row["rail"]["translation"][0]
        require(abs(rail - (-4.+.01*tick)) < 2e-5, f"platform stopped at tick {tick}")
        require(row["fork"]["translation"] == [rail, 3., 0.], f"scaled weld drift at tick {tick}")
        require(row["link"]["translation"] == [3., 3.5, 0.], f"hinge drift at tick {tick}")
        drop = row["drop"]["translation"]
        require(drop == [-1., free_fall_height(tick, 2.5, .35), 0.],
                f"incorrect free fall or contact height at tick {tick}: {drop}")
        plate = row["plate"]["translation"]
        require(plate[1] == free_fall_height(tick, 1.8, .25),
                f"incorrect planar fall or contact height at tick {tick}: {plate}")
        heights.append(row["bob"]["translation"][1])
    require(max(heights) > 3.5 and min(heights) > .5, "spring did not oscillate")
    for name, height in (("drop", .35), ("plate", .25)):
        for state in states[-8:]:
            require(abs(state["watch"][name]["translation"][1] - height) < .001,
                    f"{name} missed the floor")
    return {"rail_x": rail, "spring_range": [min(heights), max(heights)]}

def write_scaled_assembly(project, assets):
    """Recreate the assembly in half-sized units and an imported Z-up basis."""
    import json
    import zlib

    settings = dict(version=1, uniform_scale=.5, swap_yz=True, flip_v=True,
                    texture_linear=False, texture_mips=False)
    for item in assets:
        if item["asset"] == "plate":
            item["source"] = "plate.gltf"
            continue
        path = project / item["source"]
        lines = path.read_text().splitlines()
        for i, line in enumerate(lines):
            if line.startswith("v "):
                x, y, z = [float(n)*2 for n in line.split()[1:]]
                lines[i] = f"v {x:.7f} {-z:.7f} {y:.7f}"
        path.write_bytes(("\n".join(lines)+"\n").encode())

    # This texture is white only at the first texel. Restoring the original
    # plate requires nearest sampling, a V flip and scaling the child offset.
    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload)))

    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 2, 2, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(b"\x00\xff\xff\xff" + bytes(10))) + chunk(b"IEND", b""))
    (project / "plate.png").write_bytes(png)
    vertices, triangles, _ = box((-.5, 0., 0.), (.5, .5, .2))
    points = [(x*2, -z*2, y*2) for x, y, z in vertices]
    raw = b"".join(struct.pack("<3f", *p) for p in points)
    raw += struct.pack("<2f", .45, .8) * len(points)
    raw += b"".join(struct.pack("<3H", *face) for face in triangles)
    (project / "plate.bin").write_bytes(raw)
    gltf = dict(
        asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=[0])],
        nodes=[dict(children=[1]), dict(mesh=0, translation=[1., 0., 0.])],
        meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1), indices=2, material=0)])],
        materials=[dict(pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))],
        textures=[dict(source=0)], images=[dict(uri="plate.png")],
        buffers=[dict(uri="plate.bin", byteLength=len(raw))],
        bufferViews=[dict(buffer=0, byteOffset=start, byteLength=size)
                     for start, size in [(0, 96), (96, 64), (160, 72)]],
        accessors=[
            dict(bufferView=0, componentType=5126, count=8, type="VEC3",
                 min=list(map(min, zip(*points))), max=list(map(max, zip(*points)))),
            dict(bufferView=1, componentType=5126, count=8, type="VEC2"),
            dict(bufferView=2, componentType=5123, count=36, type="SCALAR")])
    (project / "plate.gltf").write_bytes(json.dumps(gltf).encode())
    for item in assets:
        (project / (item["source"] + ".import.json")).write_bytes(json.dumps(settings).encode())

