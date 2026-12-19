#!/usr/bin/env python3
"""Pass 99 — scan-specific offline look-dev for the CC0 BSNN breast scan.

Loads the We Are Beautiful ``865997-BSNN-1_surface.stl`` surface patch
(positions only), puts it in an upright chest frame and renders a Cycles
look-dev frame with a material authored for this scan:

  * areola / nipple / flush masks derived from the scan geometry itself
    (both areolae are located as the frontmost points of the raised areola
    domes; mask radii come from the radial protrusion profile) — no transfer
    from the procedural chest mesh;
  * skin / areola / nipple tones, radial areola gradient, streak and
    Montgomery-gland detail, roughness, Random Walk skin SSS, coat/sheen and a
    pore / wrinkle / crease bump chain;
  * optional sparse vellus + areola-fuzz hair (procedural, deterministic);
  * studio HDRI + soft area lights, portrait camera with DOF.

Usage (Blender 5.3 Alpha — run WITHOUT --factory-startup: Cycles is a bundled
add-on that --factory-startup skips):
  /Applications/Blender.app/Contents/MacOS/Blender -b \
    --python tools/photoreal-anatomy/scan_chest_scene.py -- \
    --view wide --out /private/tmp/voxy-photoreal/renders/scan_breast_pass99_wide.png \
    --resx 1200 --resy 1500 --samples 64

Views: wide (3/4 chest), threeq (steeper 3/4), macro (un-pierced areola),
macro_pierced (areola of the breast that carries the scan ornament).

Scan facts used by this script (see docs photoreal-pass-97/98 and the scan
README): raw STL is 90 x 90 x 31.8 units, positions only.  In the raw frame the
visible (convex) side is -Z; the two areolae sit one above the other, i.e. the
scan is stored rolled 90 deg.  The upright look-dev frame used here is
    X (viewer right) = raw Y,  Y (depth, camera at -Y) = -raw Z,  Z (up) = -raw X
scaled by 0.0028 (chest width 0.252 m).  Measured on the scan:
  - un-pierced (viewer-left) nipple apex   ~ (-0.0895, 0.0125) in (X, Z)
  - viewer-right nipple apex (pierced)     ~ ( 0.0397, 0.0145) in (X, Z)
after the scale/rotation.  The script re-refines both apexes (frontmost vertex
inside a 12 mm disc) before centring the mesh so that the two apexes straddle
the origin; the measured areola-protrusion radius is ~20.5 mm and the nipple
nub radius ~6 mm.  The viewer-right nipple carries a small star/ring ornament
(part of the physical scan); the geometry is kept untouched.
"""

from __future__ import annotations

import argparse
import math
import struct
import sys
import time
from pathlib import Path

import numpy as np

import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[2]
SCAN = ROOT / "assets" / "anatomy" / "we-are-beautiful" / "865997-BSNN-1_surface.stl"
HDRI = ROOT / "assets" / "hdr" / "studio_small_03_1k.hdr"
OUT_DIR = Path("/private/tmp/voxy-photoreal/renders")

SCALE = 0.0028
# (seed X, seed Z) of the two nipple apexes in the un-centred upright frame.
# Found from the scan depth field (frontmost vertices in the two raised
# areola domes); refined again at run time inside a 12 mm disc.
APEX_SEEDS = {"normal": (-0.0895, 0.0125), "pierced": (0.0397, 0.0145)}
R_AREOLA = 0.0205  # radial protrusion (local disp) falls to ~0 at 20-22 mm
R_NIPPLE = 0.0062  # angular crease ring around the nipple apex

SEED = 20261220

# Camera recipes in the centred upright frame (metres).  `target` is either a
# fixed (x, y, z) or the name of a detected apex; `offset` (macro views) is
# eye - target.  All lenses are full-frame (36 mm sensor, fit AUTO -> the
# sensor is matched to the long edge).
VIEWS = {
    "wide": dict(eye=(-0.105, -0.600, 0.035), target=(-0.045, 0.010, -0.020), lens=65.0, fstop=4.0),
    "threeq": dict(eye=(-0.290, -0.510, 0.085), target=(-0.040, 0.010, -0.010), lens=76.0, fstop=4.0),
    "macro": dict(target="normal", offset=(-0.070, -0.275, 0.035), lens=110.0, fstop=22.0),
    "macro_pierced": dict(target="pierced", offset=(0.070, -0.275, 0.040), lens=110.0, fstop=22.0),
}


# ----------------------------------------------------------------------------
# geometry: STL -> upright metrical patch -> masks
# ----------------------------------------------------------------------------
def read_stl(path: Path):
    """Binary STL -> welded vertices + triangle index array (borrowed from prep_scan_probe)."""
    data = path.read_bytes()
    if len(data) < 84:
        raise SystemExit(f"{path}: truncated STL")
    count = struct.unpack("<I", data[80:84])[0]
    rec = np.dtype([("n", "<f4", 3), ("v", "<f4", (3, 3)), ("attr", "<u2")])
    if 84 + count * rec.itemsize != len(data):
        raise SystemExit(f"{path}: not binary STL or truncated triangles")
    tri = np.frombuffer(data, dtype=rec, count=count, offset=84)["v"].astype(np.float64).reshape(-1, 3)
    _, inv = np.unique(np.round(tri, 2), axis=0, return_inverse=True)
    inv = inv.reshape(-1)
    n = int(inv.max()) + 1
    pos = np.zeros((n, 3), np.float64)
    np.add.at(pos, inv, tri)
    pos /= np.bincount(inv)[:, None]
    idx = inv.reshape(-1, 3)
    keep = (idx[:, 0] != idx[:, 1]) & (idx[:, 1] != idx[:, 2]) & (idx[:, 0] != idx[:, 2])
    return pos, idx[keep]


def vertex_normals(P, F):
    a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    fn = np.cross(b - a, c - a)
    vn = np.zeros_like(P)
    for k in range(3):
        np.add.at(vn, F[:, k], fn)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
    return vn


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def upright(raw):
    """raw scan -> upright chest frame (X right, Y depth w/ camera at -Y, Z up), metres."""
    return np.stack([raw[:, 1], -raw[:, 2], -raw[:, 0]], axis=1) * SCALE


def refine_apex(P, seed_xz, radius=0.012, iters=5):
    """Frontmost vertex near a seed point; iterate until the point stays put."""
    x, z = seed_xz
    for _ in range(iters):
        m = np.hypot(P[:, 0] - x, P[:, 2] - z) < radius
        if not m.any():
            raise SystemExit(f"no scan vertices near apex seed {(x, z)}")
        j = int(np.argmin(np.where(m, P[:, 1], np.inf)))
        nx, nz = float(P[j, 0]), float(P[j, 2])
        if math.hypot(nx - x, nz - z) < 1e-6:
            x, z = nx, nz
            break
        x, z = nx, nz
    m = np.hypot(P[:, 0] - x, P[:, 2] - z) < radius
    j = int(np.argmin(np.where(m, P[:, 1], np.inf)))
    return np.array([P[j, 0], P[j, 1], P[j, 2]])


def curvatures(P, F):
    """Smoothed mesh curvature (Laplacian . normal / mean edge length): + convex, - concave."""
    N = vertex_normals(P, F)
    n = len(P)
    S = np.zeros((n, 3))
    C = np.zeros(n)
    E = np.zeros(n)
    for a, b in ((0, 1), (1, 2), (2, 0)):
        np.add.at(S, F[:, a], P[F[:, b]])
        np.add.at(C, F[:, a], 1)
        np.add.at(E, F[:, a], np.linalg.norm(P[F[:, b]] - P[F[:, a]], axis=1))
    curv = np.sum((P - S / np.maximum(C, 1)[:, None]) * N, axis=1) / np.maximum(E / np.maximum(C, 1), 1e-6)
    for _ in range(4):
        s = np.zeros(n)
        c = np.zeros(n)
        for a, b in ((0, 1), (1, 2), (2, 0)):
            np.add.at(s, F[:, a], curv[F[:, b]])
            np.add.at(c, F[:, a], 1)
        curv = 0.5 * curv + 0.5 * s / np.maximum(c, 1)
    return curv


def scan_masks(P, apexes):
    """Geometry-derived masks for both areolae (radial distance in the tangent XZ plane)."""
    n = len(P)
    out = {k: np.zeros(n, np.float32) for k in
           ("areola", "nipple", "areola_norm", "nipple_norm", "areola_streak", "flush")}
    for key in ("normal", "pierced"):
        ax, _, az = apexes[key]
        dx = P[:, 0] - ax
        dz = P[:, 2] - az
        r = np.hypot(dx, dz)
        th = np.arctan2(dz, dx)
        # slightly irregular, asymmetric areola border (deterministic angular harmonics)
        ra = R_AREOLA * (1.0 + 0.075 * np.sin(3 * th + 0.8) + 0.050 * np.sin(5 * th + 2.1)
                          + 0.030 * np.sin(8 * th + 0.3) + 0.020 * np.sin(13 * th + 1.2))
        u = r / ra
        a = smoothstep(1.06, 0.74, u)
        rn = R_NIPPLE * (1.0 + 0.08 * np.sin(2 * th + 0.5) + 0.05 * np.sin(4 * th + 1.7))
        v = r / rn
        nip = smoothstep(1.05, 0.72, v)
        streak = 0.5 + 0.5 * (0.50 * np.cos(11 * th + 0.7) + 0.30 * np.cos(17 * th + 2.1) + 0.20 * np.cos(5 * th + 4.0))
        flush = np.exp(-(r / (1.5 * R_AREOLA)) ** 2)
        sel = a > 0.02
        out["areola"] = np.maximum(out["areola"], a.astype(np.float32))
        out["nipple"] = np.maximum(out["nipple"], nip.astype(np.float32))
        out["areola_norm"][sel] = u[sel]
        out["nipple_norm"][sel] = v[sel]
        out["areola_streak"][sel] = streak[sel]
        out["flush"] = np.maximum(out["flush"], flush.astype(np.float32))
    out["areola_norm"] = np.clip(out["areola_norm"], 0, 1)
    out["nipple_norm"] = np.clip(out["nipple_norm"], 0, 1)
    return out


# ----------------------------------------------------------------------------
# Blender scene
# ----------------------------------------------------------------------------
def float_attr(mesh, name, values):
    a = mesh.attributes.new(name=name, type="FLOAT", domain="POINT")
    a.data.foreach_set("value", np.ascontiguousarray(values, dtype=np.float32))


def make_mesh(P, F, attrs):
    mesh = bpy.data.meshes.new("scan_breast")
    mesh.from_pydata([tuple(p) for p in P], [], [tuple(t) for t in F])
    mesh.update()
    for p in mesh.polygons:
        p.use_smooth = True
    for name, values in attrs.items():
        float_attr(mesh, name, values)
    obj = bpy.data.objects.new("scan_breast", mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def build_material():
    mat = bpy.data.materials.new("ScanBreastSkin")
    mat.use_nodes = True
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (2200, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (1800, 0)
    bsdf.subsurface_method = "RANDOM_WALK_SKIN"
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nodes.new("ShaderNodeTexCoord")
    tc.location = (-2400, 0)
    objco = tc.outputs["Object"]

    def attr(name, loc):
        n = nodes.new("ShaderNodeAttribute")
        n.attribute_name = name
        n.location = loc
        return n

    def noise(scale, detail, rough, loc, distortion=0.0, vec=None):
        n = nodes.new("ShaderNodeTexNoise")
        n.location = loc
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        n.inputs["Roughness"].default_value = rough
        n.inputs["Distortion"].default_value = distortion
        links.new(vec if vec is not None else objco, n.inputs["Vector"])
        return n

    def ramp(src, stops, loc):
        r = nodes.new("ShaderNodeValToRGB")
        r.location = loc
        el = r.color_ramp.elements
        el[0].position = stops[0][0]
        el[0].color = (*stops[0][1][:3], 1.0)
        el[1].position = stops[1][0]
        el[1].color = (*stops[1][1][:3], 1.0)
        for pos, col in stops[2:]:
            e = el.new(pos)
            e.color = (*col[:3], 1.0)
        links.new(src, r.inputs["Fac"])
        return r

    def mth(op, a, b=None, loc=(0, 0), clamp=False):
        n = nodes.new("ShaderNodeMath")
        n.operation = op
        n.use_clamp = clamp
        n.location = loc
        for i, v in enumerate((a, b)):
            if v is None:
                continue
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            elif hasattr(v, "outputs"):  # accept a Math node as shorthand for its first output
                links.new(v.outputs[0], n.inputs[i])
            else:
                links.new(v, n.inputs[i])
        return n

    def mix(fac, a, b, loc, blend="MIX"):
        n = nodes.new("ShaderNodeMixRGB")
        n.blend_type = blend
        n.location = loc
        for inp, v in (("Fac", fac), ("Color1", a), ("Color2", b)):
            if isinstance(v, (int, float)):
                n.inputs[inp].default_value = v
            elif isinstance(v, (tuple, list)):
                n.inputs[inp].default_value = (*v[:3], 1.0)
            else:
                links.new(v, n.inputs[inp])
        return n

    a_areola = attr("areola", (-2200, 900))
    a_nipple = attr("nipple", (-2200, 760))
    a_anorm = attr("areola_norm", (-2200, 620))
    a_nnorm = attr("nipple_norm", (-2200, 480))
    a_streak = attr("areola_streak", (-2200, 340))
    a_flush = attr("flush", (-2200, 200))
    a_crease = attr("crease", (-2200, 60))
    a_ridge = attr("ridge", (-2200, -80))

    # ---------------- skin base (linear RGB) ----------------
    SKIN = (0.585, 0.365, 0.285)
    n_big = noise(24.0, 5.0, 0.55, (-2000, 1150), 0.4)
    r_big = ramp(n_big.outputs["Fac"], [(0.30, (0.80, 0.75, 0.72)), (0.70, (1.16, 1.08, 1.03))], (-1750, 1150))
    n_mid = noise(95.0, 5.0, 0.62, (-2000, 1400), 0.25)
    r_mid = ramp(n_mid.outputs["Fac"], [(0.30, (0.87, 0.82, 0.79)), (0.70, (1.12, 1.06, 1.02))], (-1750, 1400))
    mott = mix(0.55, r_big.outputs["Color"], r_mid.outputs["Color"], (-1500, 1250), "MULTIPLY")
    base = mix(1.0, SKIN, mott.outputs["Color"], (-1250, 1150), "MULTIPLY")

    # warm blush / vascular variation
    n_red = noise(38.0, 4.0, 0.55, (-2000, 1650), 0.5)
    r_red = ramp(n_red.outputs["Fac"], [(0.36, (0.93, 0.90, 0.90)), (0.68, (1.10, 0.97, 0.93))], (-1750, 1650))
    base = mix(1.0, base.outputs["Color"], r_red.outputs["Color"], (-1020, 1150), "MULTIPLY")

    # faint blue subcutaneous veins
    n_vein = noise(58.0, 6.0, 0.68, (-2000, 1900), 1.0)
    r_vein = ramp(n_vein.outputs["Fac"], [(0.46, (0, 0, 0)), (0.515, (1, 1, 1)), (0.57, (0, 0, 0))], (-1750, 1900))
    vein_fac = mth("MULTIPLY", r_vein.outputs["Color"], 0.22, (-1520, 1900))
    vein_col = mix(1.0, base.outputs["Color"], (0.74, 0.77, 0.86), (-1000, 1000), "MULTIPLY")
    base = mix(vein_fac.outputs[0], base.outputs["Color"], vein_col.outputs["Color"], (-800, 1150))

    # geometry-curvature crease darkening / ridge lightening (scan-specific)
    c_dark = ramp(a_crease.outputs["Fac"], [(0.0, (1, 1, 1)), (1.0, (0.78, 0.70, 0.66))], (-1750, 2100))
    base = mix(1.0, base.outputs["Color"], c_dark.outputs["Color"], (-600, 1150), "MULTIPLY")
    c_light = ramp(a_ridge.outputs["Fac"], [(0.0, (1, 1, 1)), (1.0, (1.06, 1.04, 1.02))], (-1750, 2250))
    base = mix(1.0, base.outputs["Color"], c_light.outputs["Color"], (-440, 1150), "MULTIPLY")

    # warm flush halo around the areola
    flush_fac = mth("MULTIPLY", a_flush.outputs["Fac"], 0.35, (-1750, 2400), clamp=True)
    flush_col = mix(1.0, base.outputs["Color"], (1.12, 0.86, 0.78), (-240, 1150), "MULTIPLY")
    base = mix(flush_fac.outputs[0], base.outputs["Color"], flush_col.outputs["Color"], (-80, 1150))

    # ---------------- areola ----------------
    AREOLA = (0.385, 0.145, 0.108)
    n_anm = noise(300.0, 4.0, 0.62, (-2000, 2500), 0.7)
    r_anm = ramp(n_anm.outputs["Fac"], [(0.34, (0.90, 0.85, 0.83)), (0.68, (1.08, 1.02, 1.00))], (-1750, 2500))
    areola_col = mix(1.0, AREOLA, r_anm.outputs["Color"], (-1500, 2500), "MULTIPLY")
    r_radial = ramp(a_anorm.outputs["Fac"], [(0.0, (1.09, 1.05, 1.02)), (0.55, (1.0, 0.96, 0.92)),
                                             (0.90, (0.72, 0.62, 0.56))], (-1500, 2700))
    areola_col = mix(1.0, areola_col.outputs["Color"], r_radial.outputs["Color"], (-1250, 2500), "MULTIPLY")
    r_streak = ramp(a_streak.outputs["Fac"], [(0.25, (0.93, 0.91, 0.90)), (0.76, (1.08, 1.04, 1.02))], (-1500, 2900))
    areola_col = mix(0.60, areola_col.outputs["Color"], r_streak.outputs["Color"], (-1050, 2500), "MULTIPLY")
    n_as = noise(620.0, 5.0, 0.65, (-2000, 2850), 0.6)
    r_as = ramp(n_as.outputs["Fac"], [(0.34, (0.82, 0.75, 0.72)), (0.68, (1.11, 1.04, 1.01))], (-1750, 2850))
    areola_col = mix(1.0, areola_col.outputs["Color"], r_as.outputs["Color"], (-900, 2500), "MULTIPLY")

    # Montgomery glands: lighter bumps on the 0.38..0.95 areola ring
    vor = nodes.new("ShaderNodeTexVoronoi")
    vor.feature = "F1"
    vor.distance = "EUCLIDEAN"
    vor.inputs["Scale"].default_value = 430.0
    vor.inputs["Randomness"].default_value = 1.0
    vor.location = (-2000, 3100)
    links.new(objco, vor.inputs["Vector"])
    r_gland = ramp(vor.outputs["Distance"], [(0.0, (1, 1, 1)), (0.17, (0, 0, 0))], (-1750, 3100))
    g_lo = mth("GREATER_THAN", a_anorm.outputs["Fac"], 0.36, (-1600, 3300))
    g_hi = mth("LESS_THAN", a_anorm.outputs["Fac"], 0.95, (-1600, 3420))
    g_both = mth("MULTIPLY", g_lo.outputs[0], g_hi.outputs[0], (-1440, 3360))
    gland = mth("MULTIPLY", r_gland.outputs["Color"], g_both.outputs[0], (-1280, 3200))
    gland_fac = mth("MULTIPLY", gland.outputs[0], 0.62, (-1120, 3200))
    gland_col = mix(1.0, areola_col.outputs["Color"], (1.30, 1.17, 1.09), (-950, 2700), "MULTIPLY")
    areola_col = mix(gland_fac.outputs[0], areola_col.outputs["Color"], gland_col.outputs["Color"], (-800, 2500))

    # irregular soft border: noise-perturbed threshold on the geometry mask
    n_border = noise(210.0, 4.0, 0.62, (-2000, 3550), 0.8)
    n_border2 = noise(560.0, 4.0, 0.6, (-2000, 3660), 0.6)
    b_shift = mth("ADD", mth("MULTIPLY", mth("SUBTRACT", n_border.outputs["Fac"], 0.5, (-1750, 3550)),
                              1.2, (-1650, 3550)),
                  mth("MULTIPLY", mth("SUBTRACT", n_border2.outputs["Fac"], 0.5, (-1750, 3660)),
                      0.65, (-1650, 3660)), (-1540, 3600))
    b_add = mth("ADD", a_areola.outputs["Fac"], b_shift.outputs[0], (-1450, 3550))
    b_sub = mth("SUBTRACT", b_add.outputs[0], 0.5, (-1300, 3550))
    b_mul = mth("MULTIPLY", b_sub.outputs[0], 2.2, (-1150, 3550))
    a_soft = mth("ADD", b_mul.outputs[0], 0.5, (-1000, 3550), clamp=True)
    base = mix(a_soft.outputs[0], base.outputs["Color"], areola_col.outputs["Color"], (200, 1150))

    # ---------------- nipple ----------------
    NIPPLE = (0.295, 0.100, 0.074)
    nip_col = mix(1.0, NIPPLE, r_streak.outputs["Color"], (-700, 2700), "MULTIPLY")
    r_nshade = ramp(a_nnorm.outputs["Fac"], [(0.0, (0.80, 0.72, 0.68)), (0.30, (1.0, 0.93, 0.88)),
                                             (0.62, (1.12, 1.04, 0.98)), (1.0, (0.92, 0.84, 0.80))], (-1150, 2900))
    nip_col = mix(1.0, nip_col.outputs["Color"], r_nshade.outputs["Color"], (-420, 2700), "MULTIPLY")
    base = mix(a_nipple.outputs["Fac"], base.outputs["Color"], nip_col.outputs["Color"], (420, 1150))
    links.new(base.outputs["Color"], bsdf.inputs["Base Color"])

    # ---------------- roughness ----------------
    n_rfine = noise(1500.0, 4.0, 0.6, (-2000, 4000), 0.3)
    r_var = mth("ADD", mth("MULTIPLY", n_mid.outputs["Fac"], 0.08, (-1750, 4000)),
                mth("MULTIPLY", n_rfine.outputs["Fac"], 0.12, (-1750, 4120)), (-1600, 4050))
    sk_r = mth("ADD", r_var.outputs[0], 0.43, (-1450, 4000), clamp=True)
    ar_r = mth("ADD", r_var.outputs[0], 0.36, (-1450, 3880), clamp=True)
    r1 = nodes.new("ShaderNodeMix")
    r1.data_type = "FLOAT"
    r1.location = (-1280, 4000)
    links.new(a_areola.outputs["Fac"], r1.inputs["Factor"])
    links.new(sk_r.outputs[0], r1.inputs["A"])
    links.new(ar_r.outputs[0], r1.inputs["B"])
    r2 = nodes.new("ShaderNodeMix")
    r2.data_type = "FLOAT"
    r2.location = (-1080, 4000)
    links.new(a_nipple.outputs["Fac"], r2.inputs["Factor"])
    links.new(r1.outputs["Result"], r2.inputs["A"])
    r2.inputs["B"].default_value = 0.32
    links.new(r2.outputs["Result"], bsdf.inputs["Roughness"])

    # ---------------- subsurface scattering ----------------
    sss = mth("ADD", mth("MULTIPLY", a_areola.outputs["Fac"], 0.09, (-1080, 4100)),
              mth("MULTIPLY", a_nipple.outputs["Fac"], 0.07, (-1080, 4220)), (-920, 4150))
    sss = mth("ADD", sss.outputs[0], 0.125, (-780, 4150), clamp=True)
    links.new(sss.outputs[0], bsdf.inputs["Subsurface Weight"])
    bsdf.inputs["Subsurface Radius"].default_value = (0.0032, 0.0011, 0.00065)
    bsdf.inputs["Subsurface Scale"].default_value = 1.0
    bsdf.inputs["IOR"].default_value = 1.42
    bsdf.inputs["Specular IOR Level"].default_value = 0.38

    # ---------------- coat / sheen ----------------
    coat = mth("ADD", mth("MULTIPLY", a_areola.outputs["Fac"], 0.075, (-1080, 4350)),
               mth("MULTIPLY", a_nipple.outputs["Fac"], 0.055, (-1080, 4470)), (-920, 4400))
    coat = mth("ADD", coat.outputs[0], 0.030, (-780, 4400), clamp=True)
    links.new(coat.outputs[0], bsdf.inputs["Coat Weight"])
    bsdf.inputs["Coat Roughness"].default_value = 0.30
    bsdf.inputs["Coat IOR"].default_value = 1.4
    bsdf.inputs["Sheen Weight"].default_value = 0.14
    bsdf.inputs["Sheen Roughness"].default_value = 0.45
    bsdf.inputs["Sheen Tint"].default_value = (1.0, 0.84, 0.70, 1.0)

    # ---------------- bump chain ----------------
    # fine wrinkle noise
    n_wr = noise(520.0, 5.0, 0.58, (-2000, 4750), 0.35)
    r_wr = ramp(n_wr.outputs["Fac"], [(0.32, (0, 0, 0)), (0.68, (1, 1, 1))], (-1750, 4750))
    b_wr = nodes.new("ShaderNodeBump")
    b_wr.location = (500, 1500)
    b_wr.inputs["Strength"].default_value = 0.26
    b_wr.inputs["Distance"].default_value = 0.00055
    links.new(r_wr.outputs["Color"], b_wr.inputs["Height"])

    # skin pores (weighted off the areola)
    vorp = nodes.new("ShaderNodeTexVoronoi")
    vorp.feature = "F1"
    vorp.distance = "EUCLIDEAN"
    vorp.inputs["Scale"].default_value = 2500.0
    vorp.inputs["Randomness"].default_value = 1.0
    vorp.location = (-2000, 4950)
    links.new(objco, vorp.inputs["Vector"])
    r_pore = ramp(vorp.outputs["Distance"], [(0.0, (1, 1, 1)), (0.16, (0, 0, 0))], (-1750, 4950))
    pore_w = mth("SUBTRACT", 1.0, a_areola.outputs["Fac"], (-1500, 4950), clamp=True)
    pore = mth("MULTIPLY", r_pore.outputs["Color"], pore_w.outputs[0], (-1350, 4950))
    b_pore = nodes.new("ShaderNodeBump")
    b_pore.location = (680, 1500)
    b_pore.inputs["Strength"].default_value = 0.32
    b_pore.inputs["Distance"].default_value = 0.00035
    links.new(pore.outputs[0], b_pore.inputs["Height"])
    links.new(b_wr.outputs["Normal"], b_pore.inputs["Normal"])

    # cell microrelief
    vc = nodes.new("ShaderNodeTexVoronoi")
    vc.feature = "F1"
    vc.distance = "EUCLIDEAN"
    vc.inputs["Scale"].default_value = 1300.0
    vc.inputs["Randomness"].default_value = 1.0
    vc.location = (-2000, 5200)
    links.new(objco, vc.inputs["Vector"])
    r_cell = ramp(vc.outputs["Distance"], [(0.0, (0, 0, 0)), (0.42, (1, 1, 1))], (-1750, 5200))
    cell_w = mth("MULTIPLY", mth("SUBTRACT", 1.0, a_areola.outputs["Fac"], (-1500, 5200), clamp=True),
                 0.8, (-1350, 5200))
    cell_h = mth("MULTIPLY", r_cell.outputs["Color"], cell_w.outputs[0], (-1200, 5200))
    b_cell = nodes.new("ShaderNodeBump")
    b_cell.location = (860, 1500)
    b_cell.inputs["Strength"].default_value = 0.26
    b_cell.inputs["Distance"].default_value = 0.00042
    links.new(cell_h.outputs[0], b_cell.inputs["Height"])
    links.new(b_pore.outputs["Normal"], b_cell.inputs["Normal"])

    # areola fine skin relief
    n_af = noise(1000.0, 5.0, 0.62, (-2000, 5450), 0.5)
    r_af = ramp(n_af.outputs["Fac"], [(0.36, (0, 0, 0)), (0.66, (1, 1, 1))], (-1750, 5450))
    af_h = mth("MULTIPLY", r_af.outputs["Color"], a_areola.outputs["Fac"], (-1500, 5450))
    # areola cobblestone micro-relief (Voronoi cell edges), like wrinkled areola skin
    vd = nodes.new("ShaderNodeTexVoronoi")
    vd.feature = "DISTANCE_TO_EDGE"
    vd.voronoi_dimensions = "3D"
    vd.inputs["Scale"].default_value = 1150.0
    vd.location = (-2000, 5570)
    links.new(objco, vd.inputs["Vector"])
    r_vd = ramp(vd.outputs["Distance"], [(0.0, (1, 1, 1)), (0.055, (0, 0, 0))], (-1750, 5570))
    cob_h = mth("MULTIPLY", r_vd.outputs["Color"], a_areola.outputs["Fac"], (-1500, 5570))
    af_h = mth("ADD", af_h.outputs[0], mth("MULTIPLY", cob_h.outputs[0], 0.85, (-1350, 5570)), (-1200, 5500))
    b_af = nodes.new("ShaderNodeBump")
    b_af.location = (1040, 1500)
    b_af.inputs["Strength"].default_value = 0.44
    b_af.inputs["Distance"].default_value = 0.00034
    links.new(af_h.outputs[0], b_af.inputs["Height"])
    links.new(b_cell.outputs["Normal"], b_af.inputs["Normal"])

    # Montgomery gland bumps + radial streak ridges on the areola
    g_bump = mth("ADD", gland.outputs[0], mth("MULTIPLY", a_streak.outputs["Fac"], 0.22, (-1200, 5650)),
                 (-1040, 5650))
    b_g = nodes.new("ShaderNodeBump")
    b_g.location = (1220, 1500)
    b_g.inputs["Strength"].default_value = 0.92
    b_g.inputs["Distance"].default_value = 0.00048
    links.new(g_bump.outputs[0], b_g.inputs["Height"])
    links.new(b_af.outputs["Normal"], b_g.inputs["Normal"])

    # nipple creases (noise + Voronoi cell edges)
    n_nip = noise(900.0, 4.0, 0.6, (-2000, 5900), 0.4)
    r_nip = ramp(n_nip.outputs["Fac"], [(0.35, (0, 0, 0)), (0.65, (1, 1, 1))], (-1750, 5900))
    vn = nodes.new("ShaderNodeTexVoronoi")
    vn.feature = "DISTANCE_TO_EDGE"
    vn.voronoi_dimensions = "3D"
    vn.inputs["Scale"].default_value = 1550.0
    vn.location = (-2000, 6100)
    links.new(objco, vn.inputs["Vector"])
    r_vn = ramp(vn.outputs["Distance"], [(0.0, (1, 1, 1)), (0.045, (0, 0, 0))], (-1750, 6100))
    nip_h = mth("ADD", r_nip.outputs["Color"], mth("MULTIPLY", r_vn.outputs["Color"], 0.72, (-1500, 6100)),
                (-1350, 5950))
    nip_h = mth("MULTIPLY", nip_h.outputs[0], a_nipple.outputs["Fac"], (-1200, 5950))
    b_n = nodes.new("ShaderNodeBump")
    b_n.location = (1400, 1500)
    b_n.inputs["Strength"].default_value = 0.80
    b_n.inputs["Distance"].default_value = 0.00055
    links.new(nip_h.outputs[0], b_n.inputs["Height"])
    links.new(b_g.outputs["Normal"], b_n.inputs["Normal"])

    # isotropic grain on top
    n_grain = noise(3200.0, 5.0, 0.62, (-2000, 6350), 0.45)
    r_grain = ramp(n_grain.outputs["Fac"], [(0.35, (0, 0, 0)), (0.68, (1, 1, 1))], (-1750, 6350))
    grain_h = mth("MULTIPLY", r_grain.outputs["Color"], 0.78, (-1500, 6350))
    b_grain = nodes.new("ShaderNodeBump")
    b_grain.location = (1580, 1500)
    b_grain.inputs["Strength"].default_value = 0.22
    b_grain.inputs["Distance"].default_value = 0.00022
    links.new(grain_h.outputs[0], b_grain.inputs["Height"])
    links.new(b_n.outputs["Normal"], b_grain.inputs["Normal"])
    links.new(b_grain.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


# ---------------- optional sparse vellus / areola fuzz hair ----------------
def add_hair(obj, P, F, vn, masks, seed, scale=1.0):
    rng = np.random.default_rng(seed)
    a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    fn = np.cross(b - a, c - a)
    area = 0.5 * np.linalg.norm(fn, axis=1)
    navg = vn[F].mean(axis=1)
    navg /= np.maximum(np.linalg.norm(navg, axis=1, keepdims=True), 1e-12)
    cent = (a + b + c) / 3.0
    areola = masks["areola"][F].mean(axis=1)
    nipple = masks["nipple"][F].mean(axis=1)
    crease = masks["crease"][F].mean(axis=1)

    w_v = (1.0 - areola) * (1.0 - nipple) * (1.0 - 0.6 * crease) * (0.45 + 0.55 * np.clip(masks["flush"][F].mean(axis=1), 0, 1))
    w_ar = np.exp(-((masks["areola_norm"][F].mean(axis=1) - 1.03) / 0.20) ** 2) * (1.0 - nipple)
    w_term = np.exp(-((masks["areola_norm"][F].mean(axis=1) - 1.20) / 0.35) ** 2) * 0.20

    def hair_mat(name, melanin, redness, rough, radial, coat, rnd, tint=(1.0, 1.0, 1.0)):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        o = nt.nodes.new("ShaderNodeOutputMaterial")
        hb = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
        hb.parametrization = "MELANIN"
        hb.inputs["Melanin"].default_value = melanin
        hb.inputs["Melanin Redness"].default_value = redness
        hb.inputs["Tint"].default_value = (tint[0], tint[1], tint[2], 1.0)
        hb.inputs["Roughness"].default_value = rough
        hb.inputs["Radial Roughness"].default_value = radial
        hb.inputs["Coat"].default_value = coat
        hb.inputs["IOR"].default_value = 1.55
        hb.inputs["Random Color"].default_value = rnd
        hb.inputs["Random Roughness"].default_value = 0.22
        hb.inputs["Random"].default_value = 0.55
        nt.links.new(hb.outputs["BSDF"], o.inputs["Surface"])
        return m

    def add_sys(name, weight, count, len_fn, segs, rad, mat, curl, n_dir, bias, rnd,
                gravity=(0.0, 0.0, -0.16), taper=0.68):
        if count <= 0:
            return
        w = np.maximum(weight, 0.0) * area
        cand = np.where(w > 0)[0]
        if len(cand) == 0:
            return
        pr = w[cand] / w[cand].sum()
        pick = rng.choice(cand, size=count, replace=True, p=pr)
        pts_all, radii_all = [], []
        for fi in pick:
            r1 = math.sqrt(rng.random())
            r2 = rng.random()
            bc = (1 - r1, r1 * (1 - r2), r1 * r2)
            root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
            n = navg[fi]
            rv = rng.normal(0.0, 1.0, 3)
            rv /= max(np.linalg.norm(rv), 1e-9)
            d = n * n_dir + np.array(bias) + rv * rnd
            d /= max(np.linalg.norm(d), 1e-9)
            length = float(len_fn(rng))
            pts = [root.copy()]
            p = root.copy()
            for j in range(segs):
                t = (j + 1) / segs
                c2 = rng.normal(0.0, 1.0, 3) * curl + np.array(gravity) * (0.35 + t)
                d = d + c2 * 0.55
                d /= max(np.linalg.norm(d), 1e-9)
                p = p + d * (length / segs)
                pts.append(p.copy())
            br = rad * (0.78 + 0.45 * rng.random()) * (0.75 + 0.25 * min(1.0, length / 0.0025))
            for j, pt in enumerate(pts):
                pts_all.append((float(pt[0]), float(pt[1]), float(pt[2])))
                radii_all.append(br * (1.0 - taper * (j / segs)))
        cu = bpy.data.hair_curves.new(name)
        cu.add_curves([segs + 1] * count)
        for i, pt in enumerate(cu.points):
            pt.position = pts_all[i]
            pt.radius = radii_all[i]
        cu.materials.append(mat)
        ob = bpy.data.objects.new(name, cu)
        bpy.context.scene.collection.objects.link(ob)
        print("HAIR", name, count, "strands x", segs + 1)

    mat_vellus = hair_mat("ScanVellus", 0.30, 0.36, 0.52, 0.66, 0.02, 0.35, tint=(0.95, 0.82, 0.68))
    mat_areola = hair_mat("ScanAreolaFuzz", 0.62, 0.40, 0.44, 0.62, 0.03, 0.28)
    mat_term = hair_mat("ScanTerminal", 0.72, 0.42, 0.42, 0.60, 0.04, 0.25)

    add_sys("ScanVellus", w_v, int(2200 * scale), lambda r: 0.00026 + 0.00080 * (r.beta(1.6, 2.3) ** 1.1),
            3, 0.000016, mat_vellus, 0.24, 0.38, (0.04, 0.02, -0.55), 0.42)
    add_sys("ScanAreolaFuzz", w_ar, int(170 * scale), lambda r: 0.0010 + 0.0022 * r.beta(1.5, 2.0),
            4, 0.000030, mat_areola, 0.30, 0.62, (0.03, 0.0, -0.25), 0.35,
            gravity=(0.0, 0.0, -0.12))
    add_sys("ScanTerminal", w_term, int(22 * scale), lambda r: 0.0017 + 0.0028 * r.beta(1.4, 2.2),
            4, 0.000038, mat_term, 0.34, 0.68, (0.03, 0.0, -0.30), 0.35,
            gravity=(0.0, 0.0, -0.14))


# ---------------- world / lights / camera ----------------
def aim(o, target):
    d = Vector(target) - o.location
    o.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def aim_camera(cam, target, up=(0.0, 0.0, 1.0)):
    eye = cam.location.copy()
    f = (Vector(target) - eye).normalized()
    upw = Vector(up).normalized()
    right = f.cross(upw).normalized()
    upc = right.cross(f).normalized()
    m = Matrix(((right.x, upc.x, -f.x), (right.y, upc.y, -f.y), (right.z, upc.z, -f.z)))
    cam.rotation_euler = m.to_euler()


def area_light(name, loc, target, energy, size, color=(1, 1, 1)):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy = energy
    ld.color = color
    ld.shape = "DISK"
    ld.size = size
    ob = bpy.data.objects.new(name, ld)
    bpy.context.scene.collection.objects.link(ob)
    ob.location = loc
    aim(ob, target)
    return ob


def build_world_and_lights(hdri, background=0.06):
    sc = bpy.context.scene
    world = bpy.data.worlds.new("World")
    sc.world = world
    world.use_nodes = True
    wn, wl = world.node_tree.nodes, world.node_tree.links
    wn.clear()
    wout = wn.new("ShaderNodeOutputWorld")
    wbg = wn.new("ShaderNodeBackground")
    wtex = wn.new("ShaderNodeTexEnvironment")
    wtex.image = bpy.data.images.load(str(hdri))
    wmap = wn.new("ShaderNodeMapping")
    wmap.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(140.0))
    wcoord = wn.new("ShaderNodeTexCoord")
    wl.new(wcoord.outputs["Generated"], wmap.inputs["Vector"])
    wl.new(wmap.outputs["Vector"], wtex.inputs["Vector"])
    wl.new(wtex.outputs["Color"], wbg.inputs["Color"])
    wbg.inputs["Strength"].default_value = background
    wl.new(wbg.outputs["Background"], wout.inputs["Surface"])

    T = (0.0, 0.01, -0.01)
    area_light("Key", (-0.56, -0.46, 0.47), T, 13.0, 0.34, (1.0, 0.92, 0.84))
    area_light("Fill", (0.62, -0.36, 0.40), T, 0.55, 0.80, (0.82, 0.90, 1.0))
    area_light("Rim", (0.42, 0.30, 0.08), (0.0, 0.02, 0.03), 3.4, 0.26, (1.0, 0.82, 0.70))
    area_light("Bounce", (-0.05, -0.34, 0.44), T, 0.25, 0.55, (1.0, 0.86, 0.76))

    # dark studio backdrop behind the chest (camera looks +Y)
    bpy.ops.mesh.primitive_plane_add(size=5.0, location=(0.0, 0.42, 0.0), rotation=(math.pi / 2.0, 0.0, 0.0))
    back = bpy.context.object
    back.name = "Backdrop"
    bmat = bpy.data.materials.new("Backdrop")
    bmat.use_nodes = True
    bbsdf = bmat.node_tree.nodes.get("Principled BSDF")
    bbsdf.inputs["Base Color"].default_value = (0.012, 0.010, 0.009, 1.0)
    bbsdf.inputs["Roughness"].default_value = 0.9
    back.data.materials.append(bmat)


def build_camera(view, apexes, args):
    sc = bpy.context.scene
    v = VIEWS[view]
    if "offset" in v:
        target = apexes[v["target"]].copy()
        eye = target + np.array(v["offset"])
    else:
        target = np.array(v["target"], dtype=float)
        eye = np.array(v["eye"], dtype=float)
    cam_data = bpy.data.cameras.new("Camera")
    cam = bpy.data.objects.new("Camera", cam_data)
    sc.collection.objects.link(cam)
    cam.location = tuple(eye)
    aim_camera(cam, tuple(target))
    cam_data.lens = v["lens"]
    cam_data.sensor_width = 36.0
    cam_data.sensor_fit = "AUTO"
    cam_data.clip_start = 0.01
    cam_data.clip_end = 20.0
    cam_data.dof.use_dof = not args.no_dof
    cam_data.dof.focus_distance = float(np.linalg.norm(np.array(target) - eye))
    cam_data.dof.aperture_fstop = v["fstop"]
    cam_data.dof.aperture_blades = 7
    sc.camera = cam
    print("CAMERA", view, "eye", eye.round(4).tolist(), "target", target.round(4).tolist(),
          "lens", v["lens"], "fstop", v["fstop"], "focus", round(float(cam_data.dof.focus_distance), 4))
    return cam


# ----------------------------------------------------------------------------
def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--view", default="wide", choices=sorted(VIEWS))
    ap.add_argument("--out", default=None)
    ap.add_argument("--resx", type=int, default=1200)
    ap.add_argument("--resy", type=int, default=1500)
    ap.add_argument("--samples", type=int, default=64)
    ap.add_argument("--exposure", type=float, default=0.0)
    ap.add_argument("--no-dof", action="store_true")
    ap.add_argument("--no-hair", action="store_true")
    ap.add_argument("--hair-scale", type=float, default=1.0)
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument("--scan", default=str(SCAN))
    ap.add_argument("--hdri", default=str(HDRI))
    return ap.parse_args(argv)


def main():
    t0 = time.time()
    args = parse_args()
    out = Path(args.out) if args.out else OUT_DIR / f"scan_breast_pass99_{args.view}.png"
    out.parent.mkdir(parents=True, exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0

    # ---- geometry / masks ----
    raw, F = read_stl(Path(args.scan))
    P = upright(raw)
    apexes = {k: refine_apex(P, seed) for k, seed in APEX_SEEDS.items()}
    ctr = np.mean([apexes[k] for k in ("normal", "pierced")], axis=0)
    P = P - ctr
    apexes = {k: v - ctr for k, v in apexes.items()}
    vn = vertex_normals(P, F)
    curv = curvatures(P, F)
    masks = scan_masks(P, apexes)
    masks["crease"] = np.clip((-curv - 0.02) / 0.12, 0.0, 1.0).astype(np.float32)
    masks["ridge"] = np.clip((curv - 0.03) / 0.12, 0.0, 1.0).astype(np.float32)
    print("SCAN", args.scan)
    print("MESH verts=%d tris=%d bbox=%s..%s" % (len(P), len(F), P.min(0).round(3).tolist(), P.max(0).round(3).tolist()))
    for k in ("normal", "pierced"):
        print("APEX", k, apexes[k].round(4).tolist())
    print("MASK areola>0.5: %d  nipple>0.5: %d  crease max %.2f" %
          ((masks["areola"] > 0.5).sum(), (masks["nipple"] > 0.5).sum(), float(masks["crease"].max())))

    obj = make_mesh(P, F, masks)
    obj.data.materials.append(build_material())
    if not args.no_hair:
        add_hair(obj, P, F, vn, masks, args.seed, args.hair_scale)

    build_world_and_lights(Path(args.hdri))
    build_camera(args.view, apexes, args)

    # ---- render ----
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = args.samples
    sc.cycles.use_denoising = True
    sc.cycles.use_adaptive_sampling = True
    sc.cycles.adaptive_threshold = 0.015
    sc.cycles.max_bounces = 8
    sc.cycles.diffuse_bounces = 4
    sc.cycles.glossy_bounces = 6
    sc.cycles.transmission_bounces = 6
    sc.cycles.transparent_max_bounces = 8
    sc.cycles.seed = args.seed % 100000
    sc.render.resolution_x = args.resx
    sc.render.resolution_y = args.resy
    sc.render.resolution_percentage = 100
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGB"
    sc.render.image_settings.color_depth = "16"
    sc.view_settings.view_transform = "AgX"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = args.exposure
    sc.render.film_transparent = False
    sc.render.filepath = str(out)

    print("RENDER_START", out, args.resx, args.resy, args.samples, "spp CPU", flush=True)
    bpy.ops.render.render(write_still=True)
    print("RENDER_DONE", out, round(time.time() - t0, 1), "s", flush=True)


if __name__ == "__main__":
    main()
