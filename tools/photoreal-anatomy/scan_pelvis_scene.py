#!/usr/bin/env python3
"""Scan-specific Cycles look-dev for the CC0 VSNN vulva scan (pass 99).

Unlike `female_pelvis_scene.py` this scene does **not** transfer any old
`tones` / `wet` / `rough` / `patch` / hair masks from the procedural pelvis.
All masks are derived from the scan itself:

  * `ao`        - cosine-weighted BVH ambient occlusion (48 rays, max 2.2 cm),
                  deterministic; low values = cavity (vestibule, sulci).
  * `curv`      - signed cotan-Laplacian mean curvature / mean edge length,
                  > 0 = concave sulcus, < 0 = convex labia / clitoris.
  * `mucosa`    - soft elliptical vulva basin around the look-dev centre
                  (0, -0.0605, 0.03) weighted by cavity (AO) and sulcus (curv).
  * `wet`       - cavity-weighted mucosa subset (drives coat + lower roughness).
  * `erythema`  - wider soft blush around the vulva (pink gradient, not a hard
                  "pink triangle": the mask is smooth and shader-noise eroded).
  * optional pubic hair: coordinate-space mons / outer-labia field with the
                  mucosa excluded; no old hair masks are used.

The material is a Principled BSDF (RANDOM_WALK_SKIN subsurface, coat, pores,
micro-wrinkles, mottling, veins, Fordyce dots) driven by those point
attributes.  Lights / HDRI / backdrop are adapted from the old pelvis scene.

Normal orientation (important): `prep_scan_probe.py` emits winding-derived
normals that face +Y (into the body / away from the -Y camera) for VSNN.  The
pass 100-105 renders shaded that orientation as-is together with the pass-24
top soft key.  This script has two modes:
  * `--shade outward` (default) - flip winding+normals to the -Y camera side
    and use the lowered `--light front` rig (physically consistent for an
    open surface seen from -Y; used for the `close` candidate);
  * `--shade prep` + `--light soft` - keep the prep normals and the pass-24 /
    pass-105 top key, for a like-for-like A/B against pass 103/105.
AO and masks are always computed from the outward (camera-facing) normals.

Deterministic: fixed seeds, Cycles CPU by default, no `--gpu` unless asked.

Example (from the repository root):
  BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
  $BLENDER --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_scene.py -- \
    --mesh /private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json \
    --out /private/tmp/voxy-photoreal/renders/scan_vulva_pass99_close.png \
    --view close --resx 1200 --resy 1800 --samples 64

Views: close (centred front macro, f/22, outward normals), oblique (pass 105
camera: 3/4 from the right), wide (pass 103 camera: centred full vulva).
`--hair` adds the sparse scan-field pubic system (not used in the final
candidates).  `--clumped-hair` (pass 107) adds the old pass-94 clumped curly
system (`scan_clumped_hair.py`, ported from `female_pelvis_scene.py`), with the
same clumps/curls/12-segment shafts and masks retuned to the scan + v4 mucosa
field; it is mutually exclusive with `--hair`.
`--eye/--target/--lens/--fstop/--focus` override the preset.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys
import time

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DEFAULT_HDRI = os.path.join(ROOT, "assets", "hdr", "studio_small_03_1k.hdr")
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"
DEFAULT_OUT = "/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_close.png"

# Look-dev target of the scan (metres; front = -Y, Z up).  Same anchor as
# prep_scan_probe.py uses for VSNN.
VULVA_C = np.array([0.0, -0.0605, 0.030])  # noqa: N816

# camera presets: eye / target / lens (sensor 24 mm vertical) / f-stop.
# `oblique`/`wide` use the pass-105 / pass-103 cameras of the other session
# (same lens + area lights for a direct A/B); `close` is our centred macro.
VIEWS = {
    "close": dict(eye=(0.0015, -0.172, 0.0310), target=(0.0, -0.0605, 0.0300), lens=37.5, fstop=22.0),
    # pass 105 best scan angle (other session): 3/4 from the right, reads the fold depth
    "oblique": dict(eye=(0.060, -0.185, 0.0450), target=(0.0, -0.0600, 0.0280), lens=50.0, fstop=14.0),
    # pass 103 centred wide angle: whole vulva with skin context (open-patch edges intrude)
    "wide": dict(eye=(0.0, -0.200, 0.0400), target=(0.0, -0.0600, 0.0300), lens=45.0, fstop=14.0),
}


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def parse_args() -> argparse.Namespace:
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(description="scan-specific Cycles look-dev for the VSNN vulva scan")
    ap.add_argument("--mesh", default=DEFAULT_MESH)
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--view", choices=sorted(VIEWS), default="close")
    ap.add_argument("--resx", type=int, default=1200)
    ap.add_argument("--resy", type=int, default=1800)
    ap.add_argument("--samples", type=int, default=64)
    ap.add_argument("--seed", type=int, default=9917)
    ap.add_argument("--exposure", type=float, default=0.0)
    ap.add_argument("--eye", type=float, nargs=3, default=None)
    ap.add_argument("--target", type=float, nargs=3, default=None)
    ap.add_argument("--lens", type=float, default=None)
    ap.add_argument("--fstop", type=float, default=None)
    ap.add_argument("--no-dof", action="store_true")
    ap.add_argument("--focus", type=float, nargs=3, default=None, help="focus point (default: camera target)")
    ap.add_argument("--shade", choices=["outward", "prep"], default="outward",
                    help="outward = camera-facing normals (physically consistent with the -Y viewer); "
                         "prep = use prep_scan_probe winding/normals as-is (+Y), which is what pass 100-105 "
                         "effectively shaded and which the pass-24 top soft key lights")
    ap.add_argument("--light", choices=["front", "soft"], default="front",
                    help="front = lowered key/fill rig for outward normals; "
                         "soft = pass-24/pass-105 top soft-key rig (pairs with --shade prep)")
    ap.add_argument("--env-strength", type=float, default=0.075)
    ap.add_argument("--env-rot", type=float, default=120.0)
    hair_group = ap.add_mutually_exclusive_group()
    hair_group.add_argument("--hair", action="store_true", help="add sparse scan-field pubic hair")
    hair_group.add_argument("--clumped-hair", action="store_true",
                            help="add the old pass-94 clumped curly pubic hair (retuned to the scan)")
    ap.add_argument("--hair-count", type=int, default=700)
    ap.add_argument("--hair-length-scale", type=float, default=1.0)
    ap.add_argument("--hair-radius-scale", type=float, default=1.0)
    ap.add_argument("--hair-curl", type=float, default=0.42)
    ap.add_argument("--hair-segments", type=int, default=5)
    ap.add_argument("--clumped-count-scale", type=float, default=1.0,
                    help="scale old counts (2400 pubic / 900 stubble / 850 vellus)")
    ap.add_argument("--clumped-length-scale", type=float, default=1.0)
    ap.add_argument("--clumped-curl-scale", type=float, default=1.0)
    ap.add_argument("--clumped-mask-dx", type=float, default=0.0070,
                    help="x shift of the old masks to the scan vulva centre (m)")
    ap.add_argument("--clumped-seed", type=int, default=20261216)
    ap.add_argument("--ao-rays", type=int, default=48)
    ap.add_argument("--gpu", action="store_true", help="use Metal GPU (default: Cycles CPU)")
    ap.add_argument("--no-backdrop", action="store_true")
    ap.add_argument("--dump-fields", default=None, help="write derived mask fields to an .npz for diagnostics")
    ap.add_argument("--hdri", default=os.environ.get("VOXY_PHOTOREAL_HDRI", DEFAULT_HDRI))
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Scan fields: AO, curvature, masks (numpy only; no bpy data needed)
# --------------------------------------------------------------------------
def sstep(e0, e1, v):
    """Smoothstep; works with e0 > e1 for a falling edge."""
    t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def scan_curvature(pos: np.ndarray, nrm: np.ndarray, tris: np.ndarray):
    """Signed cotan-Laplacian mean curvature, normalised by mean edge length.

    > 0 = locally concave (sulcus/groove), < 0 = convex (labia/clitoris).
    """
    i0, i1, i2 = tris[:, 0], tris[:, 1], tris[:, 2]
    a, b, c = pos[i0], pos[i1], pos[i2]

    def cot(u, v):
        return (u * v).sum(1) / np.maximum(np.linalg.norm(np.cross(u, v), axis=1), 1e-12)

    # angle at i0 -> opposite edge (i1,i2); at i1 -> (i2,i0); at i2 -> (i0,i1)
    w = np.concatenate([cot(b - a, c - a), cot(c - b, a - b), cot(a - c, b - c)])
    e_u = np.concatenate([i1, i2, i0])
    e_v = np.concatenate([i2, i0, i1])
    w = np.clip(w, 0.0, 20.0)
    acc = np.zeros_like(pos)
    np.add.at(acc, e_u, w[:, None] * (pos[e_v] - pos[e_u]))
    np.add.at(acc, e_v, w[:, None] * (pos[e_u] - pos[e_v]))
    wsum = np.zeros(len(pos))
    np.add.at(wsum, e_u, w)
    np.add.at(wsum, e_v, w)
    k = acc / np.maximum(wsum, 1e-12)[:, None]
    concav = (k * nrm).sum(1)  # metres
    elen = np.linalg.norm(pos[e_v] - pos[e_u], axis=1)
    deg = np.bincount(np.concatenate([e_u, e_v]), minlength=len(pos))
    mean_e = np.zeros(len(pos))
    np.add.at(mean_e, e_u, elen)
    np.add.at(mean_e, e_v, elen)
    mean_e = mean_e / np.maximum(deg, 1)
    return concav / np.maximum(mean_e, 1e-9), mean_e


def scan_ao(pos: np.ndarray, tris: np.ndarray, nrm: np.ndarray, rays: int, seed: int):
    """Cosine-weighted BVH ambient occlusion per vertex (1 = open, 0 = occluded)."""
    from mathutils.bvhtree import BVHTree

    bvh = BVHTree.FromPolygons([tuple(p) for p in pos.tolist()],
                               [tuple(int(v) for v in t) for t in tris.tolist()],
                               all_triangles=True)
    rng = np.random.default_rng(seed)
    k = np.arange(rays) + 0.5
    r = np.sqrt(k / rays)
    phi = k * 2.399963229728653  # golden angle
    hemi = np.stack([r * np.cos(phi), r * np.sin(phi), np.sqrt(np.maximum(1.0 - r * r, 0.0))], 1)
    rots = rng.uniform(0.0, 2.0 * math.pi, len(pos))
    ao = np.ones(len(pos))
    max_dist = 0.022
    for i in range(len(pos)):
        n = nrm[i]
        ref = np.array([0.0, 0.0, 1.0]) if abs(n[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        t = np.cross(n, ref)
        t /= max(np.linalg.norm(t), 1e-12)
        b = np.cross(n, t)
        c, s = math.cos(rots[i]), math.sin(rots[i])
        t2 = t * c + b * s
        b2 = -t * s + b * c
        dirs = hemi[:, 0:1] * t2 + hemi[:, 1:2] * b2 + hemi[:, 2:3] * n
        origin = pos[i] + n * 0.00045
        hits = 0
        for d in dirs:
            if bvh.ray_cast(origin, d, max_dist)[0] is not None:
                hits += 1
        ao[i] = 1.0 - hits / rays
    return ao


def scan_masks(pos: np.ndarray, nrm: np.ndarray, tris: np.ndarray, ao_rays: int, seed: int):
    """Build all scan-derived fields.  Returns dict name -> (N,) array."""
    curv, mean_e = scan_curvature(pos, nrm, tris)
    ao = scan_ao(pos, tris, nrm, ao_rays, seed)

    x = pos[:, 0]
    z = pos[:, 2]
    # Soft elliptical vulva basin around the look-dev anchor.  The 0.0205 x
    # 0.0305 m ellipse matches the teardrop outlined by the concavity map
    # (clitoral hood ~z=0.055, introitus ~z=0.008, labia minora ~x=+-0.018).
    u = (x - VULVA_C[0]) / 0.0205
    v = (z - (VULVA_C[2] - 0.002)) / 0.0305  # basin centre z = 0.028
    r = np.sqrt(u * u + v * v)
    region = sstep(1.18, 0.62, r)
    cavity = sstep(0.975, 0.50, ao)        # AO -> cavity field (0..1)
    sulcus = sstep(0.012, 0.080, curv)     # concave grooves from mean curvature

    mucosa = region * np.clip(0.20 + 0.68 * cavity + 0.38 * sulcus, 0.0, 1.0)
    wet = region * sstep(0.18, 0.70, 0.80 * cavity + 0.38 * sulcus)
    erythema = sstep(1.45, 0.68, r) * np.clip(0.30 + 0.52 * cavity + 0.30 * sulcus, 0.0, 1.0)
    return dict(
        ao=ao, curv=curv, mucosa=np.clip(mucosa, 0, 1),
        wet=np.clip(wet, 0, 1), erythema=np.clip(erythema, 0, 1),
        region=region, cavity=cavity, sulcus=sulcus, mean_e=mean_e,
    )


# --------------------------------------------------------------------------
# Scene / mesh
# --------------------------------------------------------------------------
def load_scan(path: str):
    data = json.load(open(path))
    pos = np.asarray(data["positions"], np.float64)
    nrm_in = np.asarray(data["normals"], np.float64)
    tris = np.asarray(data["indices"], np.int64).reshape(-1, 3)
    if len(pos) == 0 or len(tris) == 0:
        raise SystemExit(f"{path}: empty scan mesh")
    # prep_scan_probe.py writes winding-derived normals that face +Y for VSNN
    # (i.e. into the body / away from the -Y camera).  Flip winding + normals so
    # the outside faces the camera; everything below uses the outward normals.
    flipped = bool(nrm_in[:, 1].mean() > 0.0)
    nrm = -nrm_in if flipped else nrm_in.copy()
    if flipped:
        tris = tris[:, ::-1].copy()
    nrm /= np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-12)
    return data, pos, nrm, tris, flipped


def set_float_attr(mesh, name: str, values) -> None:
    a = mesh.attributes.new(name=name, type="FLOAT", domain="POINT")
    a.data.foreach_set("value", np.asarray(values, np.float32))


def build_mesh(pos, nrm, tris):
    mesh = bpy.data.meshes.new("scan_vulva")
    mesh.from_pydata([tuple(p) for p in pos.tolist()], [], [tuple(int(v) for v in t) for t in tris.tolist()])
    mesh.update()
    for p in mesh.polygons:
        p.use_smooth = True
    try:
        mesh.normals_split_custom_set_from_vertices([tuple(n) for n in nrm.tolist()])
        print("CUSTOM_NORMALS_OK", flush=True)
    except Exception as e:  # pragma: no cover - Blender-version fallback
        print("CUSTOM_NORMALS_FAIL", e, flush=True)
    obj = bpy.data.objects.new("scan_vulva", mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


# --------------------------------------------------------------------------
# Node helpers
# --------------------------------------------------------------------------
def srgb(r, g, b):
    """sRGB 0..1 -> linear RGB tuple (with alpha) for shader colour sockets."""
    def lin(v):
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return (lin(r), lin(g), lin(b), 1.0)


def build_material(obj, fields):
    mat = bpy.data.materials.new("ScanVulvaSkin")
    mat.use_nodes = True
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial"); out.location = (1700, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled"); bsdf.location = (1250, 0)
    bsdf.subsurface_method = "RANDOM_WALK_SKIN"
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex = nodes.new("ShaderNodeTexCoord"); tex.location = (-1950, 150)
    objco = tex.outputs["Object"]

    def attr(name, loc):
        n = nodes.new("ShaderNodeAttribute"); n.attribute_name = name; n.location = loc
        return n

    a_muc = attr("mucosa", (-1650, 760))
    a_wet = attr("wet", (-1650, 580))
    a_ery = attr("erythema", (-1650, 400))

    def noise(scale, detail, rough, loc, distortion=0.0, coords=None):
        n = nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        n.inputs["Roughness"].default_value = rough
        n.inputs["Distortion"].default_value = distortion
        n.location = loc
        links.new(coords if coords is not None else objco, n.inputs["Vector"])
        return n

    def mapping(scale, loc, coords=None):
        m = nodes.new("ShaderNodeMapping")
        m.inputs["Scale"].default_value = scale
        m.location = loc
        links.new(coords if coords is not None else objco, m.inputs["Vector"])
        return m

    def ramp(src, stops, loc):
        r = nodes.new("ShaderNodeValToRGB"); r.location = loc
        el = r.color_ramp.elements
        el[0].position = stops[0][0]; el[0].color = stops[0][1]
        el[1].position = stops[1][0]; el[1].color = stops[1][1]
        for p, c in stops[2:]:
            e = el.new(p); e.color = c
        links.new(src, r.inputs["Fac"])
        return r

    def mix(fac, col1, col2, loc, blend="MIX"):
        m = nodes.new("ShaderNodeMixRGB"); m.blend_type = blend; m.location = loc
        if isinstance(fac, (int, float)):
            m.inputs["Fac"].default_value = fac
        else:
            links.new(fac, m.inputs["Fac"])
        for inp, val in (("Color1", col1), ("Color2", col2)):
            if isinstance(val, (tuple, list)):
                m.inputs[inp].default_value = (val[0], val[1], val[2], 1.0)
            else:
                links.new(val, m.inputs[inp])
        return m

    def mnode(op, a, b=None, loc=(0, 0), clamp=False):
        n = nodes.new("ShaderNodeMath"); n.operation = op; n.use_clamp = clamp; n.location = loc
        if isinstance(a, (int, float)):
            n.inputs[0].default_value = a
        else:
            links.new(a, n.inputs[0])
        if b is not None:
            if isinstance(b, (int, float)):
                n.inputs[1].default_value = b
            else:
                links.new(b, n.inputs[1])
        return n

    def fmix(fac, a, b, loc):
        n = nodes.new("ShaderNodeMix"); n.data_type = "FLOAT"; n.location = loc
        if isinstance(fac, (int, float)):
            n.inputs["Factor"].default_value = fac
        else:
            links.new(fac, n.inputs["Factor"])
        for inp, val in (("A", a), ("B", b)):
            if isinstance(val, (int, float)):
                n.inputs[inp].default_value = val
            else:
                links.new(val, n.inputs[inp])
        return n

    SKIN = srgb(0.79, 0.615, 0.525)      # linear light-warm skin base (ref palette)
    MUCOSA = srgb(0.625, 0.345, 0.315)   # moist rose-brown mucosa
    BLUSH = (1.11, 0.80, 0.755, 1.0)     # multiplication tint for erythema
    VEIN = (0.76, 0.79, 0.89, 1.0)

    # ---- large / medium / fine mottling --------------------------------
    n_big = noise(28.0, 4.0, 0.55, (-1700, 1150), 0.40)
    r_big = ramp(n_big.outputs["Fac"], [(0.28, (0.80, 0.75, 0.73, 1)), (0.72, (1.14, 1.07, 1.02, 1))], (-1440, 1150))
    n_mid = noise(110.0, 5.0, 0.62, (-1700, 1350), 0.25)
    r_mid = ramp(n_mid.outputs["Fac"], [(0.28, (0.86, 0.81, 0.78, 1)), (0.72, (1.11, 1.06, 1.02, 1))], (-1440, 1350))
    mott = mix(0.55, r_big.outputs["Color"], r_mid.outputs["Color"], (-1160, 1250), "MULTIPLY")
    base = mix(1.0, SKIN, mott.outputs["Color"], (-900, 1150), "MULTIPLY")
    n_fine = noise(650.0, 3.0, 0.50, (-1700, 1550), 0.20)
    r_fine = ramp(n_fine.outputs["Fac"], [(0.30, (0.93, 0.91, 0.90, 1)), (0.70, (1.07, 1.05, 1.04, 1))], (-1440, 1550))
    base = mix(1.0, base.outputs["Color"], r_fine.outputs["Color"], (-680, 1150), "MULTIPLY")

    # ---- soft erythema blush (pink gradient, eroded in shader) ---------
    ery_col = mix(1.0, base.outputs["Color"], BLUSH, (-460, 1150), "MULTIPLY")
    ery_fac = mnode("MULTIPLY", a_ery.outputs["Fac"], 0.58, (-680, 1180), clamp=True)
    base = mix(ery_fac.outputs[0], base.outputs["Color"], ery_col.outputs["Color"], (-260, 1150))

    # ---- faint blue subcutaneous veins on dry skin ---------------------
    m_vein = mapping((1.0, 1.6, 1.0), (-1700, 1800))
    n_vein = noise(55.0, 6.0, 0.68, (-1500, 1800), 1.0, coords=m_vein.outputs["Vector"])
    r_vein = ramp(n_vein.outputs["Fac"], [(0.46, (0, 0, 0, 1)), (0.52, (1, 1, 1, 1)), (0.58, (0, 0, 0, 1))], (-1240, 1800))
    vein_col = mix(1.0, base.outputs["Color"], VEIN, (-460, 1400), "MULTIPLY")
    vein_fac = mnode("MULTIPLY", r_vein.outputs["Color"], 0.15, (-1000, 1800))
    base = mix(vein_fac.outputs[0], base.outputs["Color"], vein_col.outputs["Color"], (-20, 1150))

    # ---- mucosa colour (rose-brown, noise-varied, organic border) ------
    n_muc = noise(140.0, 4.0, 0.55, (-1700, 2050), 0.55)
    r_muc = ramp(n_muc.outputs["Fac"], [(0.30, (0.84, 0.80, 0.84, 1)), (0.70, (1.14, 1.02, 0.97, 1))], (-1440, 2050))
    muc_col = mix(1.0, MUCOSA, r_muc.outputs["Color"], (-1150, 2050), "MULTIPLY")
    n_muc2 = noise(420.0, 4.0, 0.60, (-1700, 2250), 0.35)
    r_muc2 = ramp(n_muc2.outputs["Fac"], [(0.30, (0.92, 0.90, 0.91, 1)), (0.70, (1.09, 1.05, 1.03, 1))], (-1440, 2250))
    muc_col = mix(1.0, muc_col.outputs["Color"], r_muc2.outputs["Color"], (-900, 2050), "MULTIPLY")
    n_edge = noise(95.0, 4.0, 0.55, (-1700, 2450), 0.35)
    edge_mod = mnode("SUBTRACT", n_edge.outputs["Fac"], 0.5, (-1440, 2450))
    edge_mod = mnode("MULTIPLY", edge_mod.outputs[0], 0.26, (-1300, 2450))
    muc_fac = mnode("ADD", a_muc.outputs["Fac"], edge_mod.outputs[0], (-1150, 2450), clamp=True)
    base = mix(muc_fac.outputs[0], base.outputs["Color"], muc_col.outputs["Color"], (220, 1150))

    # ---- Fordyce / sebaceous pale dots on mucosa ------------------------
    vor_f = nodes.new("ShaderNodeTexVoronoi"); vor_f.feature = "F1"; vor_f.distance = "EUCLIDEAN"
    vor_f.inputs["Scale"].default_value = 640.0; vor_f.inputs["Randomness"].default_value = 1.0
    vor_f.location = (-1700, 2700); links.new(objco, vor_f.inputs["Vector"])
    r_fd = ramp(vor_f.outputs["Distance"], [(0.0, (1, 1, 1, 1)), (0.13, (0, 0, 0, 1))], (-1440, 2700))
    fd = mnode("MULTIPLY", r_fd.outputs["Color"], a_muc.outputs["Fac"], (-1180, 2700))
    fd = mnode("MULTIPLY", fd.outputs[0], 0.30, (-1040, 2700))
    fd_col = mix(1.0, base.outputs["Color"], (1.22, 1.10, 1.06, 1), (-700, 2600), "MULTIPLY")
    base = mix(fd.outputs[0], base.outputs["Color"], fd_col.outputs["Color"], (420, 1150))
    links.new(base.outputs["Color"], bsdf.inputs["Base Color"])

    # ---- roughness ------------------------------------------------------
    rn = mnode("SUBTRACT", n_mid.outputs["Fac"], 0.5, (500, 520))
    rn = mnode("MULTIPLY", rn.outputs[0], 0.20, (640, 520))
    rn2 = mnode("SUBTRACT", n_fine.outputs["Fac"], 0.5, (500, 650))
    rn2 = mnode("MULTIPLY", rn2.outputs[0], 0.10, (640, 650))
    rn = mnode("ADD", rn.outputs[0], rn2.outputs[0], (780, 580))
    r_skin = mnode("ADD", rn.outputs[0], 0.465, (920, 520), clamp=True)
    r_muc = mnode("ADD", rn.outputs[0], 0.295, (920, 400), clamp=True)
    r1 = fmix(a_muc.outputs["Fac"], r_skin.outputs[0], r_muc.outputs[0], (1060, 470))
    wet_rough = mnode("MULTIPLY", a_wet.outputs["Fac"], 0.72, (920, 300), clamp=True)
    r2 = fmix(wet_rough.outputs[0], r1.outputs["Result"], 0.135, (1200, 470))
    links.new(r2.outputs["Result"], bsdf.inputs["Roughness"])
    bsdf.inputs["IOR"].default_value = 1.42
    bsdf.inputs["Specular IOR Level"].default_value = 0.45

    # ---- subsurface (random walk skin) ---------------------------------
    sss = mnode("MULTIPLY", a_muc.outputs["Fac"], 0.20, (960, 220))
    sss = mnode("ADD", sss.outputs[0], 0.15, (1100, 220), clamp=True)
    links.new(sss.outputs[0], bsdf.inputs["Subsurface Weight"])
    bsdf.inputs["Subsurface Radius"].default_value = (0.0038, 0.00125, 0.00070)
    bsdf.inputs["Subsurface Scale"].default_value = 1.0

    # ---- natural sheen (dry skin) --------------------------------------
    bsdf.inputs["Sheen Weight"].default_value = 0.11
    bsdf.inputs["Sheen Roughness"].default_value = 0.46
    bsdf.inputs["Sheen Tint"].default_value = (1.0, 0.85, 0.72, 1.0)

    # ---- wet coat (mucosa + cavity) ------------------------------------
    coat = mnode("MULTIPLY", a_muc.outputs["Fac"], 0.22, (960, 40))
    cwet = mnode("MULTIPLY", a_wet.outputs["Fac"], 0.38, (960, -90))
    coat = mnode("ADD", coat.outputs[0], 0.035, (1100, 40), clamp=True)
    coat = mnode("ADD", coat.outputs[0], cwet.outputs[0], (1240, 40), clamp=True)
    links.new(coat.outputs[0], bsdf.inputs["Coat Weight"])
    cr = mnode("MULTIPLY", a_muc.outputs["Fac"], -0.10, (960, -220))
    cr = mnode("ADD", cr.outputs[0], 0.29, (1100, -220))
    cr2 = mnode("MULTIPLY", a_wet.outputs["Fac"], -0.11, (960, -340))
    cr = mnode("ADD", cr.outputs[0], cr2.outputs[0], (1240, -280), clamp=True)
    links.new(cr.outputs[0], bsdf.inputs["Coat Roughness"])
    bsdf.inputs["Coat IOR"].default_value = 1.33

    # ---- bump: macro wrinkle -> micro wrinkle -> pores -> grain --------
    n_mac = noise(170.0, 5.0, 0.58, (-1700, 3300), 0.50)
    r_mac = ramp(n_mac.outputs["Fac"], [(0.33, (0, 0, 0, 1)), (0.67, (1, 1, 1, 1))], (-1440, 3300))
    mac_h = mnode("MULTIPLY", r_mac.outputs["Color"], 0.55, (-1180, 3300))

    zr = mapping((1.0, 1.0, 0.22), (-1700, 3600))
    n_wr = noise(820.0, 5.0, 0.60, (-1500, 3600), 0.35, coords=zr.outputs["Vector"])
    r_wr = ramp(n_wr.outputs["Fac"], [(0.32, (0, 0, 0, 1)), (0.68, (1, 1, 1, 1))], (-1240, 3600))
    wr_boost = mnode("MULTIPLY", a_muc.outputs["Fac"], 0.45, (-1040, 3720))
    wr_boost = mnode("ADD", wr_boost.outputs[0], 0.55, (-900, 3720))
    wr_h = mnode("MULTIPLY", r_wr.outputs["Color"], wr_boost.outputs[0], (-760, 3600))

    vor_p = nodes.new("ShaderNodeTexVoronoi"); vor_p.feature = "F1"; vor_p.distance = "EUCLIDEAN"
    vor_p.inputs["Scale"].default_value = 2600.0; vor_p.inputs["Randomness"].default_value = 1.0
    vor_p.location = (-1700, 3950); links.new(objco, vor_p.inputs["Vector"])
    r_pore = ramp(vor_p.outputs["Distance"], [(0.0, (1, 1, 1, 1)), (0.16, (0, 0, 0, 1))], (-1440, 3950))
    pore_w = mnode("MULTIPLY", a_muc.outputs["Fac"], -0.82, (-1180, 3950))
    pore_w = mnode("ADD", pore_w.outputs[0], 1.0, (-1040, 3950), clamp=True)
    pore_h = mnode("MULTIPLY", r_pore.outputs["Color"], pore_w.outputs[0], (-900, 3950))

    n_grain = noise(3300.0, 4.0, 0.62, (-1700, 4250), 0.45)
    r_grain = ramp(n_grain.outputs["Fac"], [(0.35, (0, 0, 0, 1)), (0.68, (1, 1, 1, 1))], (-1440, 4250))

    b_mac = nodes.new("ShaderNodeBump"); b_mac.location = (760, 1500)
    b_mac.inputs["Strength"].default_value = 0.20; b_mac.inputs["Distance"].default_value = 0.0012
    links.new(mac_h.outputs[0], b_mac.inputs["Height"])
    b_wr = nodes.new("ShaderNodeBump"); b_wr.location = (920, 1500)
    b_wr.inputs["Strength"].default_value = 0.34; b_wr.inputs["Distance"].default_value = 0.00070
    links.new(wr_h.outputs[0], b_wr.inputs["Height"]); links.new(b_mac.outputs["Normal"], b_wr.inputs["Normal"])
    b_pore = nodes.new("ShaderNodeBump"); b_pore.location = (1080, 1500)
    b_pore.inputs["Strength"].default_value = 0.44; b_pore.inputs["Distance"].default_value = 0.00032
    links.new(pore_h.outputs[0], b_pore.inputs["Height"]); links.new(b_wr.outputs["Normal"], b_pore.inputs["Normal"])
    b_grain = nodes.new("ShaderNodeBump"); b_grain.location = (1220, 1500)
    b_grain.inputs["Strength"].default_value = 0.20; b_grain.inputs["Distance"].default_value = 0.00022
    links.new(r_grain.outputs["Color"], b_grain.inputs["Height"]); links.new(b_pore.outputs["Normal"], b_grain.inputs["Normal"])
    links.new(b_grain.outputs["Normal"], bsdf.inputs["Normal"])

    obj.data.materials.append(mat)
    return mat


# --------------------------------------------------------------------------
# Scan-field pubic hair (optional; no old hair masks)
# --------------------------------------------------------------------------
def add_scan_hair(sc, pos, nrm, tris, mucosa, count=700, seed=9917, length_scale=1.0, radius_scale=1.0, curl_scale=0.42, segments=5):
    rng = np.random.default_rng(seed)
    a, b, c = pos[tris[:, 0]], pos[tris[:, 1]], pos[tris[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
    cen = (a + b + c) / 3.0
    # `tris` was winding-flipped in load_scan(), so its geometric normal is
    # outward and -fn[:,1] > 0 means front-facing.
    fn = np.cross(b - a, c - a)
    fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    x, z = cen[:, 0], cen[:, 2]
    # mons field (top, above the clitoral hood) + sparse lateral labia majora
    mons = sstep(0.036, 0.050, z) * (1.0 - sstep(0.048, 0.062, np.abs(x)))
    labia = (sstep(0.010, 0.020, np.abs(x)) * (1.0 - sstep(0.028, 0.038, np.abs(x)))
             * sstep(-0.004, 0.008, z) * (1.0 - sstep(0.040, 0.052, z)))
    mw = mucosa[tris].mean(1)
    w = 0.80 * mons + 0.36 * labia
    w *= 1.0 - 0.95 * sstep(0.02, 0.25, mw)       # never on mucosa
    w *= sstep(0.05, 0.35, -fn[:, 1])             # front-facing only
    w *= sstep(-0.012, 0.015, z)                  # skip the lower thigh strip
    cand = np.where(w > 0.02)[0]
    if len(cand) == 0 or count <= 0:
        print("HAIR_SKIP no candidates"); return None
    pr = area[cand] * w[cand]; pr /= pr.sum()
    pick = rng.choice(cand, size=count, replace=True, p=pr)

    mat = bpy.data.materials.new("ScanPubicHair"); mat.use_nodes = True
    nt = mat.node_tree; nt.nodes.clear()
    ho = nt.nodes.new("ShaderNodeOutputMaterial")
    hb = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
    hb.parametrization = "MELANIN"
    hb.inputs["Melanin"].default_value = 0.72
    hb.inputs["Melanin Redness"].default_value = 0.42
    hb.inputs["Roughness"].default_value = 0.42
    hb.inputs["Radial Roughness"].default_value = 0.62
    hb.inputs["Coat"].default_value = 0.03
    hb.inputs["IOR"].default_value = 1.55
    hb.inputs["Random Color"].default_value = 0.35
    hb.inputs["Random Roughness"].default_value = 0.25
    hb.inputs["Random"].default_value = 0.55
    nt.links.new(hb.outputs["BSDF"], ho.inputs["Surface"])

    segs = max(2, int(segments))
    pts_all, radii_all = [], []
    gravity = np.array([0.0, -0.10, -0.30])
    for fi in pick:
        r1 = math.sqrt(rng.random()); r2 = rng.random()
        bc = np.array([1.0 - r1, r1 * (1.0 - r2), r1 * r2])
        root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
        n = nrm[tris[fi]] * bc[:, None]
        n = n.sum(0); n /= max(np.linalg.norm(n), 1e-9)
        rv = rng.normal(0.0, 1.0, 3); rv /= max(np.linalg.norm(rv), 1e-9)
        d = n * 0.55 + np.array([0.0, -0.26, -0.36]) + rv * 0.42
        d /= max(np.linalg.norm(d), 1e-9)
        length = (0.0030 + 0.0060 * rng.beta(1.5, 2.2)) * length_scale
        curl = curl_scale
        p = root.copy(); pts = [p.copy()]
        for j in range(segs):
            t = (j + 1) / segs
            c2 = rng.normal(0.0, 1.0, 3) * curl + gravity * (0.35 + t)
            d = d + c2 * 0.55; d /= max(np.linalg.norm(d), 1e-9)
            p = p + d * (length / segs); pts.append(p.copy())
        br = (0.000055 + 0.000045 * rng.random()) * (0.80 + 0.20 * min(1.0, length / 0.006)) * radius_scale
        for j, pt in enumerate(pts):
            pts_all.append((float(pt[0]), float(pt[1]), float(pt[2])))
            radii_all.append(br * (1.0 - 0.80 * (j / segs)))

    cu = bpy.data.hair_curves.new("ScanPubicHair")
    cu.add_curves([segs + 1] * count)
    for i, pt in enumerate(cu.points):
        pt.position = pts_all[i]; pt.radius = radii_all[i]
    cu.materials.append(mat)
    ob = bpy.data.objects.new("ScanPubicHair", cu)
    sc.collection.objects.link(ob)
    print("HAIR_ADDED", count, "strands x", segs + 1, flush=True)
    return ob


# --------------------------------------------------------------------------
# Stage: world, backdrop, lights, camera, render settings
# --------------------------------------------------------------------------
def aim(obj, target):
    d = Vector(target) - obj.location
    obj.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def aim_camera(cam, target, up=(0.0, 0.0, 1.0)):
    """Manual look-at with an explicit world-up (+Z); no track-quat roll."""
    eye = cam.location.copy()
    f = (Vector(target) - eye).normalized()
    upw = Vector(up).normalized()
    right = f.cross(upw).normalized()
    upc = right.cross(f).normalized()
    m = Matrix(((right.x, upc.x, -f.x),
                (right.y, upc.y, -f.y),
                (right.z, upc.z, -f.z)))
    cam.rotation_euler = m.to_euler()


def area_light(sc, name, loc, target, energy, size, color=(1, 1, 1), size_y=None):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy = energy; ld.color = color
    ld.shape = "RECTANGLE" if size_y else "DISK"
    ld.size = size
    if size_y:
        ld.size_y = size_y
    ob = bpy.data.objects.new(name, ld)
    sc.collection.objects.link(ob)
    ob.location = loc
    aim(ob, target)
    return ob


def setup_stage(sc, args):
    world = bpy.data.worlds.new("World"); sc.world = world; world.use_nodes = True
    wn = world.node_tree.nodes; wl = world.node_tree.links; wn.clear()
    wout = wn.new("ShaderNodeOutputWorld"); wbg = wn.new("ShaderNodeBackground")
    wtex = wn.new("ShaderNodeTexEnvironment"); wtex.image = bpy.data.images.load(args.hdri)
    wmap = wn.new("ShaderNodeMapping")
    wmap.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(args.env_rot))
    wcoord = wn.new("ShaderNodeTexCoord")
    wl.new(wcoord.outputs["Generated"], wmap.inputs["Vector"])
    wl.new(wmap.outputs["Vector"], wtex.inputs["Vector"])
    wl.new(wtex.outputs["Color"], wbg.inputs["Color"])
    wbg.inputs["Strength"].default_value = args.env_strength
    wl.new(wbg.outputs["Background"], wout.inputs["Surface"])

    # Three-point area setup adapted from female_pelvis_scene.py.  The scan
    # surface at the vulva faces forward-DOWN (mean normal ~ (0, -0.54, -0.56)),
    # so the old pelvis key placed above the target is behind the surface
    # (mean N.L = -0.09).  Key/fill are lowered to the target plane so the
    # light hits the scan's overhanging mons and the cleft; the rim grazes the
    # right flank from near the surface.
    T = (0.0, -0.0612, 0.0300)
    if args.light == "soft":
        # pass-24 / pass-105 soft key rig (female_pelvis_scene.py in the main worktree):
        # top-left key + cool right fill + warm rim; pairs with --shade prep.
        area_light(sc, "Key", (-0.115, -0.160, 0.145), T, 0.62 * 0.92, 0.105, (1.0, 0.91, 0.82))
        area_light(sc, "Fill", (0.125, -0.165, 0.020), T, 0.075, 0.16, (0.86, 0.92, 1.0))
        area_light(sc, "Rim", (0.045, -0.050, 0.155), (0.0, -0.058, 0.020), 0.18, 0.060, (1.0, 0.78, 0.64))
    else:
        area_light(sc, "Key", (-0.115, -0.195, 0.045), T, 0.55, 0.070, (1.0, 0.93, 0.85))
        area_light(sc, "Fill", (0.115, -0.190, 0.015), T, 0.055, 0.12, (0.82, 0.90, 1.0))
        area_light(sc, "Rim", (0.060, -0.070, 0.040), (0.0, -0.058, 0.020), 0.15, 0.045, (1.0, 0.78, 0.66))
        area_light(sc, "Bounce", (0.0, -0.175, -0.055), T, 0.030, 0.10, (1.0, 0.86, 0.76))

    if not args.no_backdrop:
        bpy.ops.mesh.primitive_plane_add(size=2.0, location=(0, 0.34, 0.0),
                                         rotation=(math.radians(90), 0, 0))
        back = bpy.context.object; back.name = "Backdrop"
        bmat = bpy.data.materials.new("Backdrop"); bmat.use_nodes = True
        bbsdf = bmat.node_tree.nodes.get("Principled BSDF")
        bbsdf.inputs["Base Color"].default_value = (0.028, 0.026, 0.028, 1)
        bbsdf.inputs["Roughness"].default_value = 0.75
        back.data.materials.append(bmat)


def setup_camera(sc, args):
    view = VIEWS[args.view]
    eye = tuple(args.eye) if args.eye is not None else view["eye"]
    target = tuple(args.target) if args.target is not None else view["target"]
    lens = args.lens if args.lens is not None else view["lens"]
    fstop = args.fstop if args.fstop is not None else view["fstop"]
    cam_data = bpy.data.cameras.new("Camera")
    cam = bpy.data.objects.new("Camera", cam_data)
    sc.collection.objects.link(cam)
    cam.location = eye
    aim_camera(cam, target)
    cam_data.sensor_fit = "VERTICAL"
    cam_data.sensor_height = 24.0
    cam_data.lens = lens
    cam_data.clip_start = 0.002
    cam_data.clip_end = 20.0
    cam_data.dof.use_dof = not args.no_dof
    focus_pt = tuple(args.focus) if args.focus is not None else target
    cam_data.dof.focus_distance = (Vector(eye) - Vector(focus_pt)).length
    cam_data.dof.aperture_fstop = fstop
    cam_data.dof.aperture_blades = 7
    sc.camera = cam
    return cam, eye, target, lens, fstop


def setup_render(sc, args):
    sc.render.engine = "CYCLES"
    if args.gpu:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "METAL"; prefs.get_devices()
        for d in prefs.devices:
            d.use = (d.type == "METAL")
        sc.cycles.device = "GPU"
    else:
        sc.cycles.device = "CPU"
    sc.cycles.samples = args.samples
    sc.cycles.use_denoising = True
    sc.cycles.use_adaptive_sampling = True
    sc.cycles.adaptive_threshold = 0.02
    sc.cycles.adaptive_min_samples = 8
    sc.cycles.max_bounces = 8
    sc.cycles.diffuse_bounces = 4
    sc.cycles.glossy_bounces = 6
    sc.cycles.transmission_bounces = 6
    sc.cycles.transparent_max_bounces = 8
    sc.cycles.seed = args.seed
    sc.cycles.use_animated_seed = False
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
    sc.render.filepath = args.out


# --------------------------------------------------------------------------
def main() -> int:
    t0 = time.time()
    args = parse_args()
    if not os.path.exists(args.mesh):
        raise SystemExit(f"missing scan mesh: {args.mesh}")
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0

    data, pos, nrm, tris, flipped = load_scan(args.mesh)
    print(f"SCAN {args.mesh}: {len(pos)} verts, {len(tris)} tris, bbox "
          f"{pos.min(0).round(3)} .. {pos.max(0).round(3)}, flipped_normals={flipped}", flush=True)
    fields = scan_masks(pos, nrm, tris, args.ao_rays, args.seed)
    print("MASKSTATS " + json.dumps({
        "ao_p05": round(float(np.percentile(fields["ao"], 5)), 3),
        "mucosa_gt05": int((fields["mucosa"] > 0.5).sum()),
        "wet_gt05": int((fields["wet"] > 0.5).sum()),
        "erythema_gt05": int((fields["erythema"] > 0.5).sum()),
        "mucosa_sum": round(float(fields["mucosa"].sum()), 1),
    }), flush=True)

    # `fields` always come from the outward (camera-facing) fields.  For mesh
    # shading, --shade prep restores the prep_scan_probe winding (+Y normals),
    # matching how pass 100-105 lit the scan (see docstring / pass-99 notes).
    shade_nrm, shade_tris = nrm, tris
    if args.shade == "prep":
        shade_nrm = -nrm if flipped else nrm
        shade_tris = tris[:, ::-1].copy() if flipped else tris
    if args.dump_fields:
        np.savez(args.dump_fields, **{k: fields[k] for k in
                 ("mucosa", "wet", "erythema", "ao", "curv", "region", "cavity", "sulcus")})
        print("FIELDS_SAVED", args.dump_fields, flush=True)
    obj = build_mesh(pos, shade_nrm, shade_tris)
    for name in ("mucosa", "wet", "erythema", "ao", "curv"):
        set_float_attr(obj.data, name, fields[name])
    build_material(obj, fields)
    if args.hair:
        if args.shade == "prep":
            print("HAIR_SKIP --hair needs --shade outward (uses outward normals/winding)", flush=True)
        else:
            add_scan_hair(sc, pos, nrm, tris, fields["mucosa"], count=args.hair_count, seed=args.seed + 17, length_scale=args.hair_length_scale, radius_scale=args.hair_radius_scale, curl_scale=args.hair_curl, segments=args.hair_segments)
    if args.clumped_hair:
        # Old pass-94 clumped curly system, ported in scan_clumped_hair.py.
        # Always uses the outward scan arrays (pos/nrm/tris), independent of
        # --shade (which only affects the skin mesh normals).
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        from scan_clumped_hair import add_clumped_hair
        add_clumped_hair(
            sc, pos, nrm, tris, fields["mucosa"],
            pubic_count=int(round(2400 * args.clumped_count_scale)),
            stubble_count=int(round(900 * args.clumped_count_scale)),
            vellus_count=int(round(850 * args.clumped_count_scale)),
            seed=args.clumped_seed,
            length_scale=args.clumped_length_scale,
            curl_scale=args.clumped_curl_scale,
            mask_dx=args.clumped_mask_dx,
        )
    setup_stage(sc, args)
    cam, eye, target, lens, fstop = setup_camera(sc, args)
    setup_render(sc, args)

    print("RENDER_START", args.out, args.resx, args.resy, args.samples,
          "view=" + args.view, "lens=" + str(lens), "fstop=" + str(fstop), flush=True)
    bpy.ops.render.render(write_still=True)
    print("RENDER_DONE", args.out, round(time.time() - t0, 2), flush=True)
    print("SCENE_SUMMARY " + json.dumps({
        "mesh": args.mesh, "out": args.out, "view": args.view,
        "res": [args.resx, args.resy], "samples": args.samples,
        "eye": list(eye), "target": list(target), "lens": lens,
        "fstop": fstop, "dof": (not args.no_dof), "hair": bool(args.hair),
        "hair_count": args.hair_count if args.hair else 0,
        "clumped_hair": bool(args.clumped_hair),
        "clumped_counts": ([int(round(2400 * args.clumped_count_scale)),
                            int(round(900 * args.clumped_count_scale)),
                            int(round(850 * args.clumped_count_scale))]
                           if args.clumped_hair else []),
        "clumped_length_scale": args.clumped_length_scale if args.clumped_hair else None,
        "clumped_curl_scale": args.clumped_curl_scale if args.clumped_hair else None,
        "clumped_mask_dx": args.clumped_mask_dx if args.clumped_hair else None,
        "clumped_seed": args.clumped_seed if args.clumped_hair else None,
        "ao_rays": args.ao_rays, "seed": args.seed, "exposure": args.exposure,
        "shade": args.shade, "light": args.light, "env_strength": args.env_strength,
        "device": "GPU" if args.gpu else "CPU", "seconds": round(time.time() - t0, 2),
    }), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
