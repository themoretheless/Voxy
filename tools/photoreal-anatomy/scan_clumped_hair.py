#!/usr/bin/env python3
"""Clumped curly pubic hair for the VSNN scan (pass 107).

Adapted from the old procedural pelvis system (`add_procedural_hair` in
`female_pelvis_scene.py`, pass 32/94): same clumped-root placement, same
12-segment curled pubic shafts, 4-segment stubble / vellus, tapered radii and
the same four Principled Hair BSDF materials (dark / mid / stubble / vellus).

Only the spatial masks are retuned for the scan geometry:

  * the VSNN mucosa centroid sits at x ~ +0.007 (the scan's vulva is ~7 mm
    right of the pass-99 look-dev anchor x=0), so the old x edges are
    translated by `mask_dx`;
  * the scan's labia majora / mons are wider than the old procedural pelvis,
    so the mask strips are widened (mons |x| <= 0.026, majora |x| 0.011-0.030
    around the shifted centre);
  * the scan-derived v4 `mucosa` field gates the roots off the mucosa, and
    back-facing triangles / the lower crop edge are excluded.

Clump, curl, segment count, taper and material logic are kept from the old
function.  Call after `build_material()` in `scan_pelvis_scene.py` with the
outward (camera-facing) scan arrays returned by `load_scan()`.
"""
from __future__ import annotations

import json
import math

import bpy
import numpy as np

# The scan's vulva basin is ~7 mm to the right of the pass-99 anchor (x=0);
# the old procedural masks were symmetric around the midline.  Measured from
# the v4 mucosa field centroid (area weighted x ~= 0.0071).
SCAN_VULVA_DX = 0.0070

# Old `add_procedural_hair` defaults: pubic 2400, stubble 900, vellus 850
# (the pass-94 call used the same 2400 pubic with 1400 stubble / 1100 vellus).
DEFAULT_PUBIC = 2400
DEFAULT_STUBBLE = 900
DEFAULT_VELLUS = 850
DEFAULT_SEED = 20261216


def _ss(e0, e1, v):
    """Smoothstep; also works for e0 > e1 (falling edge)."""
    t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def clumped_masks(cen, area, fn, mucosa, dx=SCAN_VULVA_DX):
    """Spatial root weights for the three hair modes on the scan triangles.

    `cen` (M,3) triangle centroids, `area` (M,), `fn` (M,3) unit outward
    triangle normals (from the winding-flipped `load_scan()` tris; they point
    toward the -Y camera), `mucosa` (M,) per-triangle mean of the v4 field.

    The shapes follow the old pass-94 masks (mons top band + lateral labia
    majora strips + perineum) with the scan offset / widened x edges; the
    scan `mucosa` field removes the central mucosa.
    """
    x = cen[:, 0] - dx
    z = cen[:, 2]
    ax = np.abs(x)

    # --- old pass-32/94 masks, widened for the scan geometry ---
    # mons: top band above the clitoral hood (old: z 0.050-0.066, |x|<0.009)
    w_mons = _ss(0.043, 0.052, z) * (1.0 - _ss(0.063, 0.068, z)) * (1.0 - _ss(0.016, 0.026, ax))
    # labia majora: lateral strips either side of the vulva
    # (old: |x| 0.0058-0.0108, z 0.003-0.040)
    w_majora = (_ss(0.011, 0.014, ax) * (1.0 - _ss(0.021, 0.030, ax))
                * _ss(0.000, 0.006, z) * (1.0 - _ss(0.038, 0.050, z)))
    # perineum / below the fourchette (old: z<0.013, |x|<0.008)
    w_peri = (_ss(0.010, 0.002, z) * (1.0 - _ss(0.007, 0.014, ax))
              * (1.0 - _ss(-0.014, -0.004, z)))

    w_pubic = np.clip(0.68 * w_mons + 1.0 * w_majora + 0.50 * w_peri, 0.0, 1.0)
    w_stubble = np.clip(
        0.35 * w_mons
        + 0.85 * _ss(0.012, 0.015, ax) * (1.0 - _ss(0.022, 0.030, ax))
        * _ss(0.001, 0.006, z) * (1.0 - _ss(0.042, 0.054, z))
        + 0.50 * w_peri,
        0.0, 1.0)
    w_vellus = np.clip(
        _ss(0.018, 0.024, ax) * (1.0 - _ss(0.030, 0.040, ax))
        * _ss(0.000, 0.005, z) * (1.0 - _ss(0.038, 0.050, z))
        + 0.30 * w_mons + 0.30 * w_peri,
        0.0, 1.0)

    # --- scan gates: no roots on mucosa, back faces or below the crop ---
    keep_muc = 1.0 - 0.97 * _ss(0.05, 0.30, mucosa)
    front = _ss(0.05, 0.35, -fn[:, 1])   # outward normals in load_scan() face -Y
    low = _ss(-0.012, 0.000, z)
    gate = keep_muc * front * low
    return dict(
        mons=w_mons, majora=w_majora, peri=w_peri,
        pubic=w_pubic * gate, stubble=w_stubble * gate, vellus=w_vellus * gate,
        gate=gate,
    )


def add_clumped_hair(sc, pos, nrm, tris, mucosa, *, pubic_count=DEFAULT_PUBIC,
                     stubble_count=DEFAULT_STUBBLE, vellus_count=DEFAULT_VELLUS,
                     seed=DEFAULT_SEED, length_scale=1.0, radius_scale=1.0,
                     curl_scale=1.0, mask_dx=SCAN_VULVA_DX):
    """Add the old clumped curly pubic hair system to the scan scene.

    `pos`, `nrm`, `tris` must be the OUTWARD scan arrays from `load_scan()`
    (winding flipped toward the -Y camera), `mucosa` the v4 per-vertex field.
    Returns a list of created curve objects (or [] if skipped).
    """
    rng = np.random.default_rng(seed)
    pos = np.asarray(pos, dtype=np.float64)
    tris = np.asarray(tris, dtype=np.int64).reshape(-1, 3)
    a = pos[tris[:, 0]]
    b = pos[tris[:, 1]]
    c = pos[tris[:, 2]]
    fn = np.cross(b - a, c - a)
    area = 0.5 * np.linalg.norm(fn, axis=1)
    fn = fn / np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    if float(fn[:, 1].mean()) > 0.0:   # should not happen for load_scan() outward tris
        raise ValueError("clumped hair needs outward (camera-facing -Y) triangle winding")
    cent = (a + b + c) / 3.0
    mu_t = np.asarray(mucosa, dtype=np.float64)[tris].mean(1)

    masks = clumped_masks(cent, area, fn, mu_t, dx=mask_dx)
    w_pubic = masks["pubic"]
    w_stubble = masks["stubble"]
    w_vellus = masks["vellus"]

    def _share(w):
        sel = w > 0.03
        if not np.any(sel):
            return 0.0
        return float(area[sel].sum() / area.sum())

    print("CLUMPED_MASKS " + json.dumps({
        "dx": mask_dx,
        "area_share_pubic": round(_share(w_pubic), 4),
        "area_share_stubble": round(_share(w_stubble), 4),
        "area_share_vellus": round(_share(w_vellus), 4),
        "mucosa_mean_pubic": round(float(np.average(
            mu_t[w_pubic > 0.03], weights=(area * w_pubic)[w_pubic > 0.03])), 3)
        if np.any(w_pubic > 0.03) else None,
        "cand_pubic": int((w_pubic > 0.03).sum()),
    }), flush=True)

    # ---------------- old pass-32/94 hair materials ----------------
    def make_material(name, melanin, redness, rough, radial, coat, rnd_color,
                      tint=(1.0, 1.0, 1.0)):
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        nt = mat.node_tree
        nt.nodes.clear()
        outn = nt.nodes.new("ShaderNodeOutputMaterial")
        hb = nt.nodes.new("ShaderNodeBsdfHairPrincipled")
        hb.parametrization = "MELANIN"
        hb.inputs["Melanin"].default_value = melanin
        hb.inputs["Melanin Redness"].default_value = redness
        hb.inputs["Tint"].default_value = (tint[0], tint[1], tint[2], 1.0)
        hb.inputs["Roughness"].default_value = rough
        hb.inputs["Radial Roughness"].default_value = radial
        hb.inputs["Coat"].default_value = coat
        hb.inputs["IOR"].default_value = 1.55
        hb.inputs["Random Color"].default_value = rnd_color
        hb.inputs["Random Roughness"].default_value = 0.22
        hb.inputs["Random"].default_value = 0.55
        nt.links.new(hb.outputs["BSDF"], outn.inputs["Surface"])
        return mat

    def rot_axis(v, axis, ang):
        c = math.cos(ang)
        s = math.sin(ang)
        return v * c + np.cross(axis, v) * s + axis * np.dot(axis, v) * (1.0 - c)

    def clump_roots(weight, n_clumps, hairs_per_clump, clump_radius):
        cand = np.where(weight > 0.03)[0]
        if len(cand) == 0:
            return []
        probs = area[cand] * weight[cand]
        probs /= probs.sum()
        cc = rng.choice(cand, size=n_clumps, replace=True, p=probs)
        out = []
        for cf in cc:
            center = cent[cf]
            d = np.linalg.norm(cent[cand] - center, axis=1)
            near = cand[(d < clump_radius) & (weight[cand] > 0.03)]
            if len(near) < 4:
                near = cand[np.argsort(d)[:8]]
            near = np.unique(near)
            w = area[near] * weight[near]
            w /= w.sum()
            n_here = max(6, int(hairs_per_clump * (0.65 + 0.7 * rng.random())))
            fs = rng.choice(near, size=n_here, replace=True, p=w)
            axis = rng.normal(0, 1, 3)
            axis /= max(np.linalg.norm(axis), 1e-9)
            curl_axis = rng.normal(0, 1, 3)
            curl_axis /= max(np.linalg.norm(curl_axis), 1e-9)
            curl_step = 0.26 + 0.36 * rng.random()
            out.append((fs, axis, curl_axis, curl_step))
        return out

    created = []

    def emit(name, roots_spec, fallback_spec, material, mode):
        pts_all = []
        radii_all = []

        # roots_spec: list of (faces, axis, curl_axis, curl_step);
        # fallback_spec: (count, weight) for scattered singles.
        def add_one(fi, axis, curl_axis, curl_step, is_clump):
            r1 = math.sqrt(rng.random())
            r2 = rng.random()
            bc = (1 - r1, r1 * (1 - r2), r1 * r2)
            root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
            n = fn[fi]
            sx = 1.0 if (root[0] - mask_dx) >= 0 else -1.0
            rv = rng.normal(0, 1, 3)
            rv /= max(np.linalg.norm(rv), 1e-9)
            if mode == "pubic":
                length = (0.0007 + 0.0032 * (rng.beta(1.4, 2.2) ** 1.15)) * length_scale
                if rng.random() < 0.06:
                    length *= 1.90
                segs = 12
                d = n * 0.52 + np.array([sx * 0.26, 0.0, -0.38]) + rv * 0.42 + axis * 0.30
                d /= max(np.linalg.norm(d), 1e-9)
                br = 0.000047 * (0.78 + 0.44 * rng.random()) * (0.78 + 0.22 * min(1.0, length / 0.004))
                taper = 0.86
                gravity = np.array([0.0, -0.10, -0.26])
            elif mode == "stubble":
                length = (0.00022 + 0.00080 * (rng.random() ** 1.3)) * length_scale
                segs = 4
                d = n * 0.88 + rv * 0.22 + np.array([sx * 0.08, 0.0, -0.12])
                d /= max(np.linalg.norm(d), 1e-9)
                br = 0.000050 * (0.8 + 0.4 * rng.random())
                taper = 0.70
                gravity = np.array([0.0, -0.02, -0.06])
            else:  # vellus
                length = (0.00030 + 0.00095 * (rng.beta(1.6, 2.3) ** 1.1)) * length_scale
                segs = 4
                d = n * 0.34 + np.array([sx * 0.20, 0.03, -0.60]) + rv * 0.34
                d /= max(np.linalg.norm(d), 1e-9)
                br = 0.000018 * (0.8 + 0.4 * rng.random())
                taper = 0.68
                gravity = np.array([0.0, 0.0, -0.08])
            if mode == "pubic" and is_clump:
                d = d + axis * 0.25
                d /= max(np.linalg.norm(d), 1e-9)
            pts = [root.copy()]
            p = root.copy()
            for j in range(segs):
                t = (j + 1) / segs
                if mode == "pubic":
                    step = curl_step * curl_scale * (0.7 + 0.5 * rng.random()) * (0.8 + 0.4 * (1.0 - t))
                    d = rot_axis(d, curl_axis, step) * 0.78 + d * 0.22
                    d = d + gravity * 0.22 + np.array([sx * 0.05, 0.0, -0.10]) * 0.35
                else:
                    d = d + rng.normal(0, 1, 3) * (0.16 if mode == "stubble" else 0.14) + gravity * 0.22
                d /= max(np.linalg.norm(d), 1e-9)
                p = p + d * (length / segs)
                pts.append(p.copy())
            for j, pt in enumerate(pts):
                pts_all.append((float(pt[0]), float(pt[1]), float(pt[2])))
                radii_all.append(br * radius_scale * (1.0 - taper * (j / segs)))

        for faces, axis, curl_axis, curl_step in roots_spec:
            for fi in faces:
                add_one(int(fi), axis, curl_axis, curl_step, True)
        if fallback_spec is not None:
            count, weight = fallback_spec
            cand = np.where(weight > 0.03)[0]
            if len(cand) > 0 and count > 0:
                pr = area[cand] * weight[cand]
                pr /= pr.sum()
                for fi in rng.choice(cand, size=count, replace=True, p=pr):
                    ax2 = rng.normal(0, 1, 3)
                    ax2 /= max(np.linalg.norm(ax2), 1e-9)
                    ca = rng.normal(0, 1, 3)
                    ca /= max(np.linalg.norm(ca), 1e-9)
                    add_one(int(fi), ax2, ca, 0.34 + 0.40 * rng.random(), False)
        if not pts_all:
            return
        cu = bpy.data.hair_curves.new(name)
        per = 13 if mode == "pubic" else 5
        cu.add_curves([per] * (len(pts_all) // per))
        for i, pt in enumerate(cu.points):
            pt.position = pts_all[i]
            pt.radius = radii_all[i]
        cu.materials.append(material)
        hobj = bpy.data.objects.new(name, cu)
        sc.collection.objects.link(hobj)
        created.append(hobj)
        print("HAIR", name, len(pts_all) // per, "strands x", per, "pts", flush=True)

    mat_dark = make_material("ClumpHairDark", melanin=0.90, redness=0.44, rough=0.38,
                             radial=0.58, coat=0.05, rnd_color=0.24)
    mat_mid = make_material("ClumpHairMid", melanin=0.72, redness=0.42, rough=0.42,
                            radial=0.62, coat=0.04, rnd_color=0.28)
    mat_stubble = make_material("ClumpHairStubble", melanin=0.91, redness=0.40, rough=0.48,
                                radial=0.65, coat=0.02, rnd_color=0.18)
    mat_vellus = make_material("ClumpHairVellus", melanin=0.34, redness=0.38, rough=0.52,
                               radial=0.68, coat=0.02, rnd_color=0.30,
                               tint=(0.95, 0.82, 0.68))

    n_dark = int(round(pubic_count * 0.70))
    n_mid = int(pubic_count) - n_dark
    # old clump layout: 24 dark clumps x ~13 hairs + 12 mid clumps x ~11 hairs
    # (plus scattered singles to reach the pubic count).
    cl_dark = clump_roots(w_pubic, 24, 13, 0.0024)
    cl_mid = clump_roots(w_pubic, 12, 11, 0.0026)
    emit("ClumpPubicDark", cl_dark,
         (max(0, n_dark - sum(len(f) for f, *_ in cl_dark)), w_pubic), mat_dark, "pubic")
    emit("ClumpPubicMid", cl_mid,
         (max(0, n_mid - sum(len(f) for f, *_ in cl_mid)), w_pubic), mat_mid, "pubic")
    emit("ClumpStubble", [], (int(stubble_count), w_stubble), mat_stubble, "stubble")
    emit("ClumpVellus", [], (int(vellus_count), w_vellus), mat_vellus, "vellus")

    total = sum(len(c.data.points) for c in created)
    print("CLUMPED_HAIR_ADDED objects", len(created), "points", total,
          "counts", dict(pubic=int(pubic_count), stubble=int(stubble_count), vellus=int(vellus_count)),
          "length_scale", length_scale, "curl_scale", curl_scale, flush=True)
    return created
