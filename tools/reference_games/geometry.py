"""CC0 geometry helpers for the reference projects. Python 3, standard library."""
import json
from math import cos, sin, sqrt, tau
from pathlib import Path
import struct


def add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def scale(a, s):
    return tuple(x * s for x in a)


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return y * k - z * j, z * i - x * k, x * j - y * i


def unit(v):
    return scale(v, 1 / sqrt(sum(x * x for x in v)))


def linear(channel):
    """Decode a normalized sRGB channel for glTF COLOR_0 and Voxy materials."""
    return channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4


def rgb(color, light=1):
    return tuple(round(linear(min(1.0, max(0.0, n * light / 255))) * 65535)
                 for n in bytes.fromhex(color))


def shade(normal):
    return 0.66 + 0.27 * normal[1] + 0.11 * normal[2] - 0.12 * normal[0]


class Mesh:
    def __init__(self):
        self.positions = []
        self.normals = []
        self.colors = []
        self.indices = []

    def face(self, pts, color, lit=False, normals=None):
        normal = unit(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])))
        base = len(self.positions)
        colors = [color] * len(pts) if isinstance(color, str) else color
        assert len(colors) == len(pts)
        self.positions.extend(pts)
        self.normals.extend(normals or [normal] * len(pts))
        self.colors.extend(rgb(c, shade(normal) if lit else 1) for c in colors)
        for i in range(2, len(pts)):
            self.indices.extend((base, base + i - 1, base + i))

    def barrel(self, rings, color, lit=False, caps=True):
        if caps:
            self.face(rings[0], color, lit)
            self.face(rings[-1][::-1], color, lit)
        for bot, top in zip(rings, rings[1:]):
            for i in range(len(bot)):
                self.face([bot[i-1], top[i-1], top[i], bot[i]], color, lit)

    def box(self, center, size, color, bevel=0, lit=True, yaw=0):
        x, y, z = center
        a, h, b = scale(size, 0.5)
        d = min(bevel, h * 0.9, a * 0.9, b * 0.9)
        outline = [(-a, -b), (a, -b), (a, b), (-a, b)]
        if d:
            outline = [(-a+d,-b), (a-d,-b), (a,-b+d), (a,b-d), (a-d,b), (-a+d,b), (-a,b-d), (-a,-b+d)]
        ca, sa = cos(yaw), sin(yaw)
        def ring(yy, inset):
            return [(x + u * (1-inset/a) * ca - v * (1-inset/b) * sa, y+yy,
                     z + u * (1-inset/a) * sa + v * (1-inset/b) * ca) for u, v in outline]
        rings = [ring(-h, d), ring(-h+d, 0), ring(h-d, 0), ring(h, d)] if d else [ring(-h, 0), ring(h, 0)]
        self.barrel(rings, color, lit)

    def lathe(self, center, profile, color, sides=24, lit=True):
        points = [(cos(tau * i / sides), sin(tau * i / sides)) for i in range(sides)]
        self.barrel([[add(center, (r * x, y, r * z)) for x, z in points] for y, r in profile], color, lit)

    def disc(self, center, r, color, sides=32, ratio=1.):
        self.face([add(center, (r * cos(tau*i/sides), 0, -ratio * r * sin(tau*i/sides))) for i in range(sides)], color)

    def ring(self, center, r, width, color, sides=48, vertical=False, start=0, end=1):
        def point(i, radius):
            t = tau * (start + (end-start)*i/sides)
            a, b = radius * cos(t), radius * sin(t)
            return add(center, (a, b, 0) if vertical else (a, 0, -b))
        for i in range(sides):
            self.face([point(i, r-width), point(i, r), point(i+1, r), point(i+1, r-width)], color)

    def tube(self, path, r, color, sides=10, reference=(0, 1, 0), smooth=True):
        """Closed sweep, parallel rings in the path's local tangent frame."""
        rings = []
        for i, pt in enumerate(path):
            tangent = unit(sub(path[(i+1) % len(path)], path[i-1]))
            u = unit(cross(reference, tangent))
            v = cross(tangent, u)
            ring = []
            for j in range(sides):
                t = tau * j / sides
                n = add(scale(u, cos(t)), scale(v, sin(t)))
                ring.append((add(pt, scale(n, r)), n))
            rings.append(ring)
        for i, b in enumerate(rings):
            a = rings[i-1]
            for j in range(sides):
                pts, normals = zip(a[j-1], a[j], b[j], b[j-1])
                self.face(pts, color, normals=normals if smooth else None)

    def save(self, project, name):
        """One self-contained glTF 2.0 mesh with per-vertex color and normals."""
        path = Path(__file__).resolve().parents[2] / "examples" / ("reference-" + project) / "models" / (name + ".glb")
        self.save_glb(path, name)

    def save_glb(self, path, name):
        assert 0 < len(self.positions) <= 65536 and len(self.indices) <= 196608
        blob = bytearray()
        views, accessors = [], []

        def attribute(data, fmt, component, kind, **extra):
            offset = len(blob)
            for value in data:
                blob.extend(struct.pack("<" + fmt, *value))
            accessors.append(dict(bufferView=len(views), componentType=component, count=len(data), type=kind, **extra))
            views.append(dict(buffer=0, byteOffset=offset, byteLength=len(blob) - offset))
            blob.extend(bytes(-len(blob) % 4))

        attribute(self.positions, "3f", 5126, "VEC3", min=list(map(min, zip(*self.positions))),
                  max=list(map(max, zip(*self.positions))))
        attribute(self.normals, "3f", 5126, "VEC3")
        attribute([(*color, 65535) for color in self.colors], "4H", 5123, "VEC4", normalized=True)
        attribute([(i,) for i in self.indices], "H", 5123, "SCALAR")
        doc = dict(
            asset=dict(version="2.0", generator="Voxy examples", copyright="CC0-1.0"),
            scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)],
            meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, COLOR_0=2), indices=3)])],
            buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=accessors,
        )
        meta = json.dumps(doc, separators=(",", ":")).encode("ascii")
        meta += b" " * (-len(meta) % 4)
        header = struct.pack("<4s4I", b"glTF", 2, 28 + len(meta) + len(blob), len(meta), 0x4E4F534A)
        path.write_bytes(header + meta + struct.pack("<II", len(blob), 0x004E4942) + blob)
        print(path.name, len(self.positions), "vertices,", path.stat().st_size, "bytes")
