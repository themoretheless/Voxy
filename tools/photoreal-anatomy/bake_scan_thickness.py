#!/usr/bin/env python3
"""Pass 103 - first geometric thickness map for the VSNN 865997 vulva scan.

Run with Blender in background mode (uses `mathutils.bvhtree.BVHTree`):

  /Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup \
      --python tools/photoreal-anatomy/bake_scan_thickness.py -- \
      --mesh /private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json \
      --outdir assets/anatomy/we-are-beautiful/derived/extras

Why this is a *proxy* and not a measured tissue depth
-----------------------------------------------------
The VSNN scan is an OPEN single-boundary surface (one 1097-edge boundary loop,
no closed back side).  A straight inward ray from just below the surface
(`p - n*eps`, direction `-n`) therefore has no "far side" to exit through on
most of the mesh: it usually escapes to infinity (no hit).  What it does hit
are opposing walls of folds: e.g. the introitus rim (2-10 mm) and long
cross-patch traversals (20-100 mm, not anatomical thickness).

The script measures both and reports them separately:

  * `ray_hit` / `ray_m`  - the literal straight inward normal ray (max
    `--ray-max`, default 100 mm).  Its hit rate on VSNN is only ~6.4 % and
    >80 % of those hits are > 30 mm cross-patch traversals.  It is kept as a
    diagnostic / audit field, NOT as the shader map.
  * `hemi_*`             - a 32-ray cosine-weighted bundle in the INWARD
    hemisphere around `-n` (plus the straight `-n` ray).  The minimum inward
    return is a "distance to the nearest opposing wall" (local thinness)
    estimate; vertices where no ray returns within `--max-thickness` get the
    bounded fallback = `--max-thickness` (30 mm cap).
  * `thickness_m`        - the filled per-vertex field:
        min(ray_m, hemi_min_m, max_thickness)   (bounded fallback = cap)
  * `thinness`           - 1 - thickness_m / max_thickness  (1 = thin → more SSS)

All rays start `--eps` (0.5 mm) inside the surface; hits on the vertex's own
incident triangles are skipped by stepping past them.  A fixed seed reproduces
the same ray bundle and the same bytes.

Outputs (default `--outdir .../derived/extras`, prefix `vsn_865997`):
  vsn_865997_thickness_2048.png       16-bit grey, Non-Color: raw thickness,
                                       value = mm / 100.0 (0..100 mm full scale)
  vsn_865997_thickness_norm_2048.png  8-bit grey, Non-Color: clip(t / max, 0, 1)
                                       (0 = thin, 1 = thick / >= max)
  vsn_865997_thinness_2048.png        8-bit grey, Non-Color: 255 - norm
                                       (1 = thin → more SSS; direct shader use)
  vsn_865997_height_2048.png          optional aux map: pseudo-height from the
                                       signed cotan-Laplacian mean curvature
                                       (1 = convex ridge, 0 = concave sulcus,
                                       0.5 = flat); NOT a metric height.
  vsn_865997_thickness_manifest.json  method, params, stats, correlations,
                                       validation, hashes.
  vsn_865997_thickness_field.npz      per-vertex fields (thickness_m, ray_m,
                                       ray_hit, hemi_*, thinness, curv, ...).

All maps are UV-rasterised (barycentric fill, per-pixel-centre sampling, 2048²)
from the existing `vsn_865997_uv.npz` (same UV array as the pass 100/101 maps),
dilated by `--dilate 8` px like the other bakes; pixels outside the dilated UV
coverage are filled with "thick" (norm=1, thinness=0, raw=cap) so unpadded
sampling can never add SSS.

Existing manifests / verify_scan_pbr.py are untouched: everything new lives in
`derived/extras/` and the new manifest has its own schema.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
import os
import sys
import time

import bpy  # noqa: F401  (required for mathutils.bvhtree + Blender execution)
import numpy as np
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"
DEFAULT_DERIVED = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_OUTDIR = os.path.join(DEFAULT_DERIVED, "extras")
DEFAULT_PREFIX = "vsn_865997"


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def parse_args() -> argparse.Namespace:
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(
        description="Pass 103: geometric thickness map (BVH inward rays) for the VSNN scan")
    ap.add_argument("--mesh", default=DEFAULT_MESH, help="scan JSON from prep_scan_probe.py")
    ap.add_argument("--uv", default=None,
                    help="UV npz (default: <derived>/<prefix>_uv.npz)")
    ap.add_argument("--outdir", default=DEFAULT_OUTDIR)
    ap.add_argument("--prefix", default=DEFAULT_PREFIX)
    ap.add_argument("--res", type=int, default=2048, help="square map resolution")
    ap.add_argument("--max-thickness", type=float, default=0.030,
                    help="bounded fallback / cap in metres (default 30 mm)")
    ap.add_argument("--ray-max", type=float, default=0.100,
                    help="max length of the literal straight inward normal ray (m)")
    ap.add_argument("--eps", type=float, default=0.0005,
                    help="start the ray this far inside the surface (m)")
    ap.add_argument("--hemi-rays", type=int, default=32,
                    help="cosine-weighted inward hemisphere rays per vertex (default 32)")
    ap.add_argument("--seed", type=int, default=9917)
    ap.add_argument("--dilate", type=int, default=8,
                    help="UV dilation margin in pixels (default 8, matches the pass-100 bake margin)")
    ap.add_argument("--curv-clip", type=float, default=0.10,
                    help="|curv| value mapped to 0/1 in the curvature pseudo-height map")
    ap.add_argument("--smooth", type=int, default=2,
                    help="Laplacian smoothing iterations (lambda=0.5) on thickness_m after the ray "
                         "query; 0 = raw min-return field (default 2: removes 32-ray salt-and-pepper)")
    ap.add_argument("--no-height", action="store_true", help="skip the curvature pseudo-height map")
    ap.add_argument("--ref-dir", default=None,
                    help="dir with the pass-100 2048 maps used for correlations "
                         "(default: parent of --outdir if it is 'extras', else <derived>)")
    ap.add_argument("--no-correlations", action="store_true")
    ap.add_argument("--no-validate", action="store_true")
    ap.add_argument("--field-out", default=None,
                    help="per-vertex field npz (default: <outdir>/<prefix>_thickness_field.npz)")
    ap.add_argument("--manifest-out", default=None,
                    help="default: <outdir>/<prefix>_thickness_manifest.json")
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Helpers
# --------------------------------------------------------------------------
def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_module(name: str, path: str):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def pct(a: np.ndarray, q: float) -> float:
    return float(np.percentile(a, q))


# --------------------------------------------------------------------------
# Thickness field (per vertex, BVH rays)
# --------------------------------------------------------------------------
def incident_faces(n_verts: int, tris: np.ndarray):
    inc = [set() for _ in range(n_verts)]
    for ti in range(len(tris)):
        a, b, c = (int(v) for v in tris[ti])
        inc[a].add(ti); inc[b].add(ti); inc[c].add(ti)
    return inc


def _first_foreign_hit(bvh, origin, direction, max_dist, inc, eps):
    """First BVH hit that is not one of the vertex's own incident faces.

    A ray starting `eps` inside the surface can clip a neighbouring triangle of
    the same 1-ring at a near-zero distance on a sharp crease; step past any
    such hit and keep going.  Returns (distance_from_origin, face_index) or
    (None, None).
    """
    t0 = 0.0
    o = origin
    for _ in range(4):
        loc, _hn, idx, dist = bvh.ray_cast(o, direction, max_dist - t0)
        if loc is None:
            return None, None
        if idx not in inc:
            return t0 + float(dist), int(idx)
        t0 += float(dist) + eps
        if t0 >= max_dist:
            return None, None
        o = origin + direction * t0
    return None, None


def compute_thickness(pos, nrm, tris, *, eps, max_thickness, ray_max, hemi_rays, seed):
    """Per-vertex geometric thickness proxy from BVH inward rays.

    Returns a dict of (N,) arrays; see module docstring for the semantics.
    """
    n_verts = len(pos)
    t0 = time.time()
    bvh = BVHTree.FromPolygons(
        [tuple(p) for p in pos.tolist()],
        [tuple(int(v) for v in t) for t in tris.tolist()],
        all_triangles=True)
    inc = incident_faces(n_verts, tris)
    print("BVH_BUILT verts=%d tris=%d %.2fs" % (n_verts, len(tris), time.time() - t0), flush=True)

    # golden-spiral cosine-weighted hemisphere directions in local frame z=+1
    k = np.arange(hemi_rays) + 0.5
    r = np.sqrt(k / hemi_rays)
    phi = k * 2.399963229728653
    hemi = np.stack([r * np.cos(phi), r * np.sin(phi),
                     np.sqrt(np.maximum(1.0 - r * r, 0.0))], 1)
    rng = np.random.default_rng(seed)
    rots = rng.uniform(0.0, 2.0 * math.pi, n_verts)

    ray_hit = np.zeros(n_verts, dtype=bool)
    ray_m = np.full(n_verts, np.inf, dtype=np.float64)
    hemi_min_m = np.full(n_verts, np.inf, dtype=np.float64)
    hemi_hits = np.zeros(n_verts, dtype=np.int32)
    hemi_mean_m = np.full(n_verts, float(max_thickness), dtype=np.float64)

    for i in range(n_verts):
        n = nrm[i]
        origin = pos[i] - n * eps

        # 1) literal straight inward normal ray (the "far-side exit" probe)
        d0 = -n
        dist0, _face0 = _first_foreign_hit(bvh, origin, d0, ray_max, inc[i], eps)
        if dist0 is not None:
            ray_hit[i] = True
            ray_m[i] = dist0 + eps

        # 2) cosine-weighted inward hemisphere bundle (inward = -n)
        ref = np.array([0.0, 0.0, 1.0]) if abs(n[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        t = np.cross(n, ref)
        t /= max(float(np.linalg.norm(t)), 1e-12)
        b = np.cross(n, t)
        c, s = math.cos(rots[i]), math.sin(rots[i])
        t2 = t * c + b * s
        b2 = -t * s + b * c
        dirs = hemi[:, 0:1] * t2 + hemi[:, 1:2] * b2 - hemi[:, 2:3] * n
        ds = np.full(hemi_rays, float(max_thickness), dtype=np.float64)
        for j in range(hemi_rays):
            d = dirs[j]
            dd, _idx = _first_foreign_hit(bvh, origin, d, max_thickness, inc[i], eps)
            if dd is not None:
                ds[j] = dd + eps
                hemi_hits[i] += 1
        hemi_min_m[i] = float(ds.min())
        hemi_mean_m[i] = float(ds.mean())

    # 3) filled field: nearest inward return (straight ray OR hemisphere min)
    #    capped at max_thickness → bounded fallback = cap where nothing returns.
    best = np.minimum(ray_m, hemi_min_m)
    thickness_m = np.minimum(best, max_thickness)
    thickness_m = np.maximum(thickness_m, 0.0)
    thinness = np.clip(1.0 - thickness_m / max_thickness, 0.0, 1.0)

    ray_clipped = np.minimum(ray_m, max_thickness)
    hemi_clipped = np.minimum(hemi_min_m, max_thickness)

    out = dict(
        thickness_m=thickness_m.astype(np.float64),
        thinness=thinness.astype(np.float64),
        ray_hit=ray_hit,
        ray_m=ray_m,                       # inf where no straight-ray hit
        ray_m_capped=ray_clipped,
        hemi_min_m=hemi_min_m,             # inf where the bundle found nothing
        hemi_min_m_capped=hemi_clipped,
        hemi_hits=hemi_hits,
        hemi_mean_m=hemi_mean_m,
        fallback=best >= max_thickness,
    )
    print("RAYS_DONE %.1fs straight_hits=%d (%.1f%%) hemi_any=%d (%.1f%%) fallback=%d (%.1f%%)"
          % (time.time() - t0, int(ray_hit.sum()), 100.0 * ray_hit.mean(),
             int((hemi_hits > 0).sum()), 100.0 * (hemi_hits > 0).mean(),
             int(out["fallback"].sum()), 100.0 * out["fallback"].mean()), flush=True)
    return out


def smooth_field(x, tris, iterations, lam=0.5):
    """Uniform Laplacian smoothing on the mesh 1-ring (neighbour average)."""
    n = len(x)
    e = np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]], 0).astype(np.int64)
    e = np.concatenate([e, e[:, ::-1]], 0)
    deg = np.bincount(e[:, 0], minlength=n).astype(np.float64)
    y = np.asarray(x, dtype=np.float64).copy()
    for _ in range(iterations):
        s = np.zeros(n, dtype=np.float64)
        np.add.at(s, e[:, 0], y[e[:, 1]])
        y = (1.0 - lam) * y + lam * s / np.maximum(deg, 1.0)
    return y


# --------------------------------------------------------------------------
# UV rasterisation (barycentric fill)
# --------------------------------------------------------------------------
def rasterize_uv(uv, tris, loop_vid, fields, res):
    """Rasterise per-vertex scalar fields into a top-down (res,res) image.

    Pixel centres are sampled; barycentrics match `bake_scan_pbr.raster_uv_mask`
    exactly, so the covered-texel count matches the pass-100 UV coverage.
    Fields is dict name -> (N,) float array.
    """
    n_tris = len(tris)
    uv_tri = uv.reshape(-1, 3, 2)
    loop_vid = loop_vid.reshape(-1, 3)
    names = list(fields)
    out = {k: np.zeros((res, res), dtype=np.float32) for k in names}
    cover = np.zeros((res, res), dtype=bool)
    tol = 1e-7
    t0 = time.time()
    for t in range(n_tris):
        u = uv_tri[t, :, 0] * res
        vtop = (1.0 - uv_tri[t, :, 1]) * res
        x0 = max(int(np.floor(u.min())), 0); x1 = min(int(np.ceil(u.max())), res)
        y0 = max(int(np.floor(vtop.min())), 0); y1 = min(int(np.ceil(vtop.max())), res)
        if x1 <= x0 or y1 <= y0:
            continue
        ax, ay = u[0], vtop[0]; bx, by = u[1], vtop[1]; cx, cy = u[2], vtop[2]
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        X = np.arange(x0, x1, dtype=np.float64)[None, :] + 0.5
        Y = np.arange(y0, y1, dtype=np.float64)[:, None] + 0.5
        w0 = ((by - cy) * (X - cx) + (cx - bx) * (Y - cy)) / den
        w1 = ((cy - ay) * (X - cx) + (ax - cx) * (Y - cy)) / den
        w2 = 1.0 - w0 - w1
        inside = (w0 >= -tol) & (w1 >= -tol) & (w2 >= -tol)
        if not inside.any():
            continue
        iy, ix = np.nonzero(inside)
        gy = iy + y0; gx = ix + x0
        cover[gy, gx] = True
        ww = np.stack([w0[iy, ix], w1[iy, ix], w2[iy, ix]], 1)
        ww = np.clip(ww, 0.0, None)
        ww /= np.maximum(ww.sum(1, keepdims=True), 1e-12)
        vid = loop_vid[t]  # (3,) vertex ids of this triangle's loops
        for name in names:
            vals = fields[name][vid]
            out[name][gy, gx] = (ww * vals[None, :]).sum(1).astype(np.float32)
    print("RASTER_DONE %d triangles %.1fs covered=%d (%.6f)"
          % (n_tris, time.time() - t0, int(cover.sum()), float(cover.mean())), flush=True)
    return cover, out


def _shift(a, dy, dx):
    """Shift 2D array a by (dy,dx); vacated cells are zero."""
    out = np.zeros_like(a)
    h, w = a.shape
    ys = slice(max(0, dy), min(h, h + dy))
    xs = slice(max(0, dx), min(w, w + dx))
    sy = slice(max(0, -dy), min(h, h - dy))
    sx = slice(max(0, -dx), min(w, w - dx))
    out[ys, xs] = a[sy, sx]
    return out


def dilate(vals, cover, radius):
    """Chebyshev dilation: fill uncovered pixels from the nearest covered value."""
    v = vals.astype(np.float32).copy()
    m = cover.copy()
    for _ in range(radius):
        nm = m.copy()
        nv = v.copy()
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dy == 0 and dx == 0:
                    continue
                sm = _shift(m, dy, dx)
                sv = _shift(v, dy, dx)
                tgt = (~nm) & sm
                if tgt.any():
                    nv[tgt] = sv[tgt]
                    nm |= tgt
        m, v = nm, nv
    return v, m


# --------------------------------------------------------------------------
# PNG helpers (same deterministic encoder as bake_scan_pbr.py)
# --------------------------------------------------------------------------
_PNG_MODULE = None


def _png_mod():
    global _PNG_MODULE
    if _PNG_MODULE is None:
        _PNG_MODULE = load_module("bake_scan_pbr", os.path.join(HERE, "bake_scan_pbr.py"))
    return _PNG_MODULE


def write_png(path, arr, channels=1):
    return _png_mod().write_png(path, arr, channels)


def png_header(path):
    return _png_mod().png_header(path)


# --------------------------------------------------------------------------
def qstats(v, qs=(0, 1, 5, 25, 50, 75, 95, 99, 100)) -> dict:
    return {("min" if q == 0 else "max" if q == 100 else f"p{q:02d}"):
            round(float(np.percentile(v, q)), 4) for q in qs} | {
        "mean": round(float(np.mean(v)), 4)}


def quantize01(x, scale):
    return np.clip(np.floor(np.clip(x, 0.0, 1.0) * scale + 0.5), 0.0, scale)


def main() -> int:
    t0 = time.time()
    args = parse_args()
    res = int(args.res)
    prefix = args.prefix
    outdir = os.path.abspath(args.outdir)
    uv_path = args.uv or os.path.join(DEFAULT_DERIVED, f"{prefix}_uv.npz")
    ref_dir = args.ref_dir
    if ref_dir is None:
        ref_dir = os.path.dirname(outdir) if os.path.basename(outdir) == "extras" else DEFAULT_DERIVED
    os.makedirs(outdir, exist_ok=True)

    if not os.path.exists(args.mesh):
        raise SystemExit(f"missing scan mesh: {args.mesh}")
    if not os.path.exists(uv_path):
        raise SystemExit(f"missing UV npz: {uv_path}")

    sp = load_module("scan_pelvis_scene", os.path.join(HERE, "scan_pelvis_scene.py"))
    data, pos, nrm, tris, flipped = sp.load_scan(args.mesh)
    print(f"SCAN {args.mesh}: {len(pos)} verts, {len(tris)} tris, flipped={flipped}", flush=True)

    uvz = np.load(uv_path)
    uv = uvz["uv"].astype(np.float64)
    uv_tris = uvz["tris"].astype(np.int64)
    loop_vid = uvz["loop_vertex_index"].astype(np.int64)
    if not np.array_equal(uv_tris, tris.astype(np.int64)):
        raise SystemExit("uv npz tris do not match the outward-flipped scan triangles")
    if len(uv) != 3 * len(tris) or len(loop_vid) != 3 * len(tris):
        raise SystemExit("uv npz loop count does not match 3 * n_tris")
    if not np.array_equal(loop_vid, tris.reshape(-1).astype(np.int64)):
        raise SystemExit("uv npz loop_vertex_index does not equal flattened triangles")
    print(f"UV_OK {uv_path}: loops={len(uv)} tris={len(uv_tris)} uv=[{uv.min():.4f},{uv.max():.4f}]", flush=True)

    # ---- per-vertex fields -------------------------------------------------
    fields = compute_thickness(
        pos, nrm, tris, eps=args.eps, max_thickness=args.max_thickness,
        ray_max=args.ray_max, hemi_rays=args.hemi_rays, seed=args.seed)

    raw_thickness_m = fields["thickness_m"].copy()
    raw_fallback = fields["fallback"].copy()   # no-return mask from the raw ray query
    at_cap_after_smoothing = raw_fallback.copy()
    if args.smooth > 0:
        sm = smooth_field(fields["thickness_m"], tris, args.smooth)
        fields["thickness_m"] = np.clip(sm, 0.0, args.max_thickness)
        fields["thinness"] = np.clip(1.0 - fields["thickness_m"] / args.max_thickness, 0.0, 1.0)
        at_cap_after_smoothing = fields["thickness_m"] >= args.max_thickness - 1e-9
        print("SMOOTHED %d iter lambda=0.5: thinness_mean %.4f raw_fallback %.4f at_cap_after_smoothing %.4f"
              % (args.smooth, float(fields["thinness"].mean()), float(raw_fallback.mean()),
                 float(at_cap_after_smoothing.mean())), flush=True)

    # signed mean curvature (pass-99 helper; >0 = concave sulcus)
    curv, mean_e = sp.scan_curvature(pos, nrm, tris)
    fields["curv"] = curv.astype(np.float64)
    if not args.no_height:
        fields["height"] = np.clip(0.5 - curv / (2.0 * args.curv_clip), 0.0, 1.0)

    # ---- rasterise to UV ----------------------------------------------------
    raster_fields = dict(
        thickness_m=fields["thickness_m"],
        thinness=fields["thinness"],
        curv=curv,
        ray_m_capped=fields["ray_m_capped"],
        hemi_min_m_capped=fields["hemi_min_m_capped"],
        fallback=fields["fallback"].astype(np.float64),
    )
    if not args.no_height:
        raster_fields["height"] = fields["height"]
    cover, rast = rasterize_uv(uv, tris, loop_vid, raster_fields, res)

    # compare coverage with the committed pass-100 UV stats (must match exactly)
    main_manifest_path = os.path.join(ref_dir, f"{prefix}_manifest.json")
    main_manifest = None
    expected_cov = None
    if os.path.exists(main_manifest_path):
        main_manifest = json.load(open(main_manifest_path))
        expected_cov = int(main_manifest["uv"]["raster_coverage_texels"])
    cov_ok = expected_cov is None or int(cover.sum()) == expected_cov
    print(f"COVERAGE got={int(cover.sum())} expected={expected_cov} ok={cov_ok}", flush=True)

    # ---- quantise + dilate ---------------------------------------------------
    t = rast["thickness_m"].astype(np.float64)  # metres, 0 where uncovered
    # uniform background = "thick" (safe: no SSS outside the islands)
    t_bg = np.where(cover, t, args.max_thickness)
    norm_bg = np.clip(t_bg / args.max_thickness, 0.0, 1.0)
    thin_bg = 1.0 - norm_bg
    if args.dilate > 0:
        t_bg, dmask = dilate(t_bg, cover, args.dilate)
        norm_bg, _ = dilate(norm_bg, cover, args.dilate)
        thin_bg, _ = dilate(thin_bg, cover, args.dilate)
    else:
        dmask = cover

    raw16 = np.round(np.clip(t_bg / 0.100, 0.0, 1.0) * 65535.0).astype(np.uint16)
    norm8 = np.round(np.clip(norm_bg, 0.0, 1.0) * 255.0).astype(np.uint8)
    thin8 = (255 - norm8).astype(np.uint8)  # exact complement

    height8 = None
    if not args.no_height:
        h_bg = np.where(cover, rast["height"], 0.5)
        if args.dilate > 0:
            h_bg, _ = dilate(h_bg, cover, args.dilate)
        height8 = np.round(np.clip(h_bg, 0.0, 1.0) * 255.0).astype(np.uint8)

    # diagnostic mask: 1 = thickness measured (a ray returned < cap), 0 = fallback
    measured8 = None
    if "fallback" in rast:
        fb = np.where(cover, rast["fallback"], 1.0)
        if args.dilate > 0:
            fb, _ = dilate(fb, cover, args.dilate)
        measured8 = np.round((1.0 - np.clip(fb, 0.0, 1.0)) * 255.0).astype(np.uint8)

    # ---- write maps ----------------------------------------------------------
    files = {}
    p_thick = os.path.join(outdir, f"{prefix}_thickness_{res}.png")
    files["thickness_raw"] = dict(path=p_thick, arr=raw16)
    p_norm = os.path.join(outdir, f"{prefix}_thickness_norm_{res}.png")
    files["thickness_norm"] = dict(path=p_norm, arr=norm8)
    p_thin = os.path.join(outdir, f"{prefix}_thinness_{res}.png")
    files["thinness"] = dict(path=p_thin, arr=thin8)
    if height8 is not None:
        p_height = os.path.join(outdir, f"{prefix}_height_{res}.png")
        files["height"] = dict(path=p_height, arr=height8)
    if measured8 is not None:
        p_meas = os.path.join(outdir, f"{prefix}_thickness_measured_{res}.png")
        files["measured"] = dict(path=p_meas, arr=measured8)
    for k, f in files.items():
        winfo = write_png(f["path"], f["arr"], 1)
        f.update(winfo)
        f["bytes"] = os.path.getsize(f["path"])
        f["sha256"] = sha256_file(f["path"])
        print("WROTE", k, f["path"], f["bytes"], "bytes", flush=True)

    # ---- stats over UV-covered texels (from the quantised maps) -------------
    def dec_rawness():
        return raw16.astype(np.float64) / 65535.0 * 0.100 * 1000.0  # mm

    tm = dec_rawness()[cover]
    nm = norm8[cover].astype(np.float64) / 255.0
    thm = thin8[cover].astype(np.float64) / 255.0
    stats = dict(
        covered_texels=int(cover.sum()),
        covered_fraction=round(float(cover.mean()), 6),
        dilated_texels=int(dmask.sum()),
        dilated_fraction=round(float(dmask.mean()), 6),
        thickness_mm=dict(qstats(tm)),
        thickness_norm=dict(qstats(nm)),
        thinness=dict(qstats(thm)),
        thickness_mm_at_p01_p99=dict(
            p01=round(float(np.percentile(tm, 1)), 3),
            p99=round(float(np.percentile(tm, 99)), 3)),
    )
    print("MAP_STATS thickness_mm " + json.dumps(stats["thickness_mm"]), flush=True)
    print("MAP_STATS thinness_mean=%.4f thinness_gt0p5_frac=%.4f"
          % (float(thm.mean()), float((thm > 0.5).mean())), flush=True)

    # ---- vertex-level stats ---------------------------------------------------
    th = fields["thickness_m"] * 1000.0
    rh = fields["ray_m"][fields["ray_hit"]] * 1000.0
    ray_wall = fields["ray_hit"] & (fields["ray_m"] <= args.max_thickness)
    ray_cross = fields["ray_hit"] & (fields["ray_m"] > args.max_thickness)
    fstats = dict(
        n_verts=int(len(pos)),
        smoothing=dict(iterations=int(args.smooth), lambda_=0.5,
                       note="uniform Laplacian on the mesh 1-ring applied to thickness_m; "
                            "ray fields (ray_m, hemi_*, fallback) stay raw"),
        thickness_mm=dict(qstats(th)),
        thickness_raw_mm_before_smoothing=dict(qstats(raw_thickness_m * 1000.0)),
        thinness=dict(qstats(fields["thinness"])),
        fraction_at_fallback_cap=round(float(raw_fallback.mean()), 5),
        fraction_at_cap_after_smoothing=round(float(at_cap_after_smoothing.mean()), 5),
        vertex_fraction_thinness_gt_0p5=round(float((fields["thinness"] > 0.5).mean()), 5),
        straight_ray=dict(
            hits=int(fields["ray_hit"].sum()),
            hit_fraction=round(float(fields["ray_hit"].mean()), 5),
            hit_mm=qstats(rh) if len(rh) else None,
            hits_le_maxt=dict(count=int(ray_wall.sum()),
                              fraction=round(float(ray_wall.mean()), 5)),
            hits_gt_maxt_cross_patch=dict(count=int(ray_cross.sum()),
                                          fraction=round(float(ray_cross.mean()), 5)),
        ),
        hemisphere_bundle=dict(
            rays_per_vertex=int(args.hemi_rays),
            vertices_with_any_hit=int((fields["hemi_hits"] > 0).sum()),
            any_hit_fraction=round(float((fields["hemi_hits"] > 0).mean()), 5),
            mean_hits_per_vertex=round(float(fields["hemi_hits"].mean()), 4),
            min_hit_mm=qstats(fields["hemi_min_m"][fields["hemi_hits"] > 0] * 1000.0),
            mean_path_mm=qstats(fields["hemi_mean_m"] * 1000.0),
        ),
    )

    # ---- correlations with the existing baked maps (informational) ----------
    # Decoded with verify_scan_pbr.decode_png (stdlib zlib, no PIL): Blender's
    # bundled Python has no PIL, so do not depend on it here.
    corr = {}
    vp = None
    try:
        vp = load_module("verify_scan_pbr", os.path.join(HERE, "verify_scan_pbr.py"))
    except Exception as e:  # pragma: no cover
        print("CORR_SKIP verify_scan_pbr import:", e, flush=True)
    if not args.no_correlations and vp is not None:
        def load_grey(name):
            p = os.path.join(ref_dir, f"{prefix}_{name}_{res}.png")
            if not os.path.exists(p):
                return None
            d = vp.decode_png(p)
            a = d["arr"].astype(np.float64)
            a /= 65535.0 if d["bit_depth"] == 16 else 255.0
            return a

        def pearson(a, b):
            a = a.ravel(); b = b.ravel()
            if a.std() < 1e-12 or b.std() < 1e-12:
                return None
            return round(float(np.corrcoef(a, b)[0, 1]), 5)

        ss = load_grey("sss_mask")
        ao = load_grey("ao")
        wet = load_grey("wet")
        c_curv = rast["curv"]
        pairs = {
            "thickness_m_vs_sss_mask": (tm, None if ss is None else ss[cover]),
            "thickness_m_vs_ao": (tm, None if ao is None else ao[cover]),
            "thickness_m_vs_wet": (tm, None if wet is None else wet[cover]),
            "thinness_vs_sss_mask": (thm, None if ss is None else ss[cover]),
            "thinness_vs_ao": (thm, None if ao is None else ao[cover]),
            "thickness_m_vs_curv": (tm, c_curv[cover]),
        }
        if height8 is not None:
            pairs["thickness_m_vs_height"] = (tm, height8[cover].astype(np.float64) / 255.0)
        for k, (a, b) in pairs.items():
            if b is not None:
                corr[k] = pearson(a, b)
        corr["_note"] = ("Pearson r over UV-covered texels only (base coverage mask, "
                         "not dilation). Informational: sss_mask=mucosa, ao=scan AO.")
        print("CORRELATIONS " + json.dumps(corr), flush=True)

    # ---- validation -----------------------------------------------------------
    checks = []

    def chk(name, ok, detail=""):
        checks.append(dict(name=name, ok=bool(ok), detail=str(detail)))
        return bool(ok)

    h_raw = png_header(p_thick); h_norm = png_header(p_norm); h_thin = png_header(p_thin)
    chk("uv_tris_match_mesh", True, f"{len(tris)} tris")
    chk("coverage_matches_pass100_manifest", cov_ok,
        f"got {int(cover.sum())} expected {expected_cov}")
    exp_frac = None
    if main_manifest is not None:
        exp_frac = main_manifest["uv"].get("raster_coverage_fraction")
    if exp_frac is not None:
        chk("coverage_fraction_matches_pass100_manifest",
            abs(float(cover.mean()) - float(exp_frac)) < 1e-6,
            f"{float(cover.mean()):.6f} vs {float(exp_frac):.6f}")
    else:
        chk("coverage_fraction_in_0_1", 0.0 < float(cover.mean()) < 1.0,
            f"{float(cover.mean()):.6f}")
    chk("png_dims_raw", h_raw["width"] == res and h_raw["height"] == res, h_raw)
    chk("png_dims_norm", h_norm["width"] == res and h_norm["height"] == res, h_norm)
    chk("png_dims_thin", h_thin["width"] == res and h_thin["height"] == res, h_thin)
    chk("png_bitdepth_raw16", h_raw["bit_depth"] == 16 and h_raw["color_type"] == 0, h_raw)
    chk("png_bitdepth_norm8", h_norm["bit_depth"] == 8 and h_norm["color_type"] == 0, h_norm)
    chk("png_bitdepth_thin8", h_thin["bit_depth"] == 8 and h_thin["color_type"] == 0, h_thin)
    chk("thickness_finite", bool(np.isfinite(tm).all()), int(tm.size))
    chk("thickness_within_cap", bool((tm >= 0).all() and (tm <= args.max_thickness * 1000 + 0.01).all()),
        f"{tm.min():.3f}..{tm.max():.3f} mm")
    chk("thinness_in_0_1", bool((thm >= 0).all() and (thm <= 1).all()),
        f"{thm.min():.4f}..{thm.max():.4f}")
    chk("norm_plus_thinness_exact_complement",
        bool(np.array_equal(norm8.astype(np.int32) + thin8.astype(np.int32), np.full_like(norm8, 255, dtype=np.int32))), "")
    chk("norm_reaches_thick_255", bool(norm8.max() == 255 and norm8.min() > 0),
        f"{int(norm8.min())}..{int(norm8.max())}")
    chk("thinness_has_zero_baseline_and_peak", bool(thin8.min() == 0 and thin8.max() > 200),
        f"{int(thin8.min())}..{int(thin8.max())}")
    chk("thickness_has_dynamic_range", bool(np.percentile(tm, 95) - np.percentile(tm, 5) > 10.0),
        f"p05={np.percentile(tm,5):.2f}mm p95={np.percentile(tm,95):.2f}mm")
    chk("thinness_has_dynamic_range", bool(np.percentile(thm, 95) - np.percentile(thm, 5) > 0.2),
        f"p05={np.percentile(thm,5):.3f} p95={np.percentile(thm,95):.3f} texel thinness")
    chk("straight_ray_hits_recorded", int(fields["ray_hit"].sum()) > 0,
        f"{int(fields['ray_hit'].sum())} hits ({100*fields['ray_hit'].mean():.2f}%)")
    if height8 is not None:
        hh = png_header(p_height)
        chk("png_dims_height", hh["width"] == res and hh["height"] == res and hh["bit_depth"] == 8, hh)
    if measured8 is not None:
        hm = png_header(p_meas)
        mf = float(measured8[cover].astype(np.float64).mean() / 255.0)
        chk("png_dims_measured", hm["width"] == res and hm["height"] == res and hm["bit_depth"] == 8, hm)
        exp_m = float((1.0 - rast["fallback"][cover]).mean())
        chk("measured_map_matches_rasterized_fallback", abs(mf - exp_m) < 0.002,
            f"texel {mf:.4f} vs rasterised fallback {exp_m:.4f} "
            f"(vertex fraction {1.0 - float(fields['fallback'].mean()):.4f})")

    # independent re-read of our own PNGs via verify_scan_pbr.decode_png
    if vp is not None:
        try:
            d_r = vp.decode_png(p_thick); d_n = vp.decode_png(p_norm); d_t = vp.decode_png(p_thin)
            chk("reread_raw_pixels_match", bool(np.array_equal(d_r["arr"], raw16)), "")
            chk("reread_norm_pixels_match", bool(np.array_equal(d_n["arr"], norm8)), "")
            chk("reread_thin_pixels_match", bool(np.array_equal(d_t["arr"], thin8)), "")
        except Exception as e:  # pragma: no cover
            chk("reread_failed", False, str(e))
    for k in ("thickness_m_vs_sss_mask", "thickness_m_vs_ao", "thinness_vs_sss_mask", "thinness_vs_ao"):
        if k in corr:
            chk("corr_finite_" + k, corr[k] is not None and bool(np.isfinite(corr[k])),
                str(corr[k]))

    n_pass = sum(1 for c in checks if c["ok"])
    ok = n_pass == len(checks)
    print(f"THICKNESS_VERIFY {'PASS' if ok else 'FAIL'} ({n_pass}/{len(checks)})", flush=True)
    for c in checks:
        if not c["ok"]:
            print("  FAIL", c["name"], c["detail"], flush=True)

    # ---- write per-vertex field npz -------------------------------------------
    field_out = args.field_out or os.path.join(outdir, f"{prefix}_thickness_field.npz")
    np.savez_compressed(
        field_out,
        thickness_m=fields["thickness_m"].astype(np.float32),
        thickness_raw_m=raw_thickness_m.astype(np.float32),
        thinness=fields["thinness"].astype(np.float32),
        ray_m=fields["ray_m"].astype(np.float32),
        ray_hit=fields["ray_hit"],
        hemi_min_m=fields["hemi_min_m"].astype(np.float32),
        hemi_hits=fields["hemi_hits"].astype(np.int16),
        hemi_mean_m=fields["hemi_mean_m"].astype(np.float32),
        fallback=raw_fallback,
        at_cap_after_smoothing=at_cap_after_smoothing,
        curv=curv.astype(np.float32),
        mean_edge_m=mean_e.astype(np.float32),
    )
    print("FIELD_SAVED", field_out, os.path.getsize(field_out), flush=True)

    # ---- manifest -------------------------------------------------------------
    map_entries = [
        dict(name="thickness", file=os.path.basename(p_thick), role=(
                "Raw geometric thickness proxy (metres → mm): 16-bit grey, encoding = mm / 100.0 "
                "(0..100 mm). thickness_m = min(straight inward normal ray, inward-hemisphere "
                "32-ray min return, 30 mm cap); cap = bounded no-hit fallback. "
                "NOT a measured tissue depth: scan is an open surface."),
             colorspace="Non-Color", bit_depth=16, channels=1,
             width=res, height=res, bytes=files["thickness_raw"]["bytes"],
             sha256=files["thickness_raw"]["sha256"],
             png_filter=files["thickness_raw"]["png_filter"],
             encoding=dict(kind="linear_mm", scale_mm=100.0, background="max_thickness"),),
        dict(name="thickness_norm", file=os.path.basename(p_norm), role=(
                "Normalised thickness: 8-bit grey, value = clip(thickness_m / max_thickness, 0, 1); "
                "0 = thin (fully measured), 1 = thick (>= 30 mm cap / no-hit fallback). "
                "Outside the dilated UV coverage: 1 (thick)."),
             colorspace="Non-Color", bit_depth=8, channels=1,
             width=res, height=res, bytes=files["thickness_norm"]["bytes"],
             sha256=files["thickness_norm"]["sha256"],
             png_filter=files["thickness_norm"]["png_filter"],
             encoding=dict(kind="unit_interval", max_thickness_m=args.max_thickness,
                           background=1.0),),
        dict(name="thinness", file=os.path.basename(p_thin), role=(
                "Shader-ready thinness = 1 - thickness_norm: 8-bit grey, 1 = thin → more SSS, "
                "0 = thick/no-hit fallback. Exact 8-bit complement of thickness_norm. "
                "Drives the pass-103 thick→SSS variant: SSS Weight/Scale += strength*range*(thinness-mean)."),
             colorspace="Non-Color", bit_depth=8, channels=1,
             width=res, height=res, bytes=files["thinness"]["bytes"],
             sha256=files["thinness"]["sha256"],
             png_filter=files["thinness"]["png_filter"],
             encoding=dict(kind="unit_interval", background=0.0,
                           formula="thinness = 1 - clip(thickness_m / max_thickness, 0, 1)"),),
    ]
    for m in map_entries:
        if m["name"] == "thickness":
            m["stats"] = stats["thickness_mm"]
        elif m["name"] == "thickness_norm":
            m["stats"] = stats["thickness_norm"]
        else:
            m["stats"] = stats["thinness"]

    diag_entries = []
    if measured8 is not None:
        diag_entries.append(dict(
            name="thickness_measured", file=os.path.basename(p_meas), role=(
                "Diagnostic mask: 1 = thickness measured (a straight/hemisphere ray returned within the "
                "30 mm cap), 0 = no return -> bounded fallback = cap. 8-bit grey, Non-Color. "
                "Not for shading; shows the 53.2 % measured footprint."),
            colorspace="Non-Color", bit_depth=8, channels=1,
            width=res, height=res, bytes=files["measured"]["bytes"],
            sha256=files["measured"]["sha256"],
            png_filter=files["measured"]["png_filter"],
            encoding=dict(kind="mask", background=0.0),
            stats=dict(measured_texel_fraction=round(float(measured8[cover].mean() / 255.0), 5)),
        ))

    aux_entries = []
    if height8 is not None:
        aux_entries.append(dict(
            name="height", file=os.path.basename(p_height), role=(
                "Auxiliary curvature pseudo-height (NOT metric): 8-bit grey from sign of the "
                "cotan-Laplacian mean curvature; 1 = convex ridge (high), 0 = concave sulcus (low), "
                "0.5 = flat. height01 = clip(0.5 - curv / (2*curv_clip), 0, 1), curv_clip=%.3f." % args.curv_clip),
            colorspace="Non-Color", bit_depth=8, channels=1,
            width=res, height=res, bytes=files["height"]["bytes"],
            sha256=files["height"]["sha256"],
            png_filter=files["height"]["png_filter"],
            encoding=dict(kind="unit_interval", background=0.5, curv_clip=args.curv_clip),
            stats=dict(qstats(height8[cover].astype(np.float64) / 255.0)),
        ))

    uv_hi = os.path.join(ref_dir, "hi4096", f"{prefix}_uv.npz")
    uv_note = "no hi4096 copy for comparison"
    if os.path.exists(uv_hi) and sha256_file(uv_hi) == sha256_file(uv_path):
        uv_note = f"identical to derived/hi4096/{prefix}_uv.npz (same UV array)"
    asset_name = (main_manifest.get("asset") if main_manifest is not None else None) or prefix
    # open-surface evidence: edges with a single incident triangle
    _e = np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]], 0).astype(np.int64)
    _e.sort(axis=1)
    _keys = _e[:, 0] * int(len(pos)) + _e[:, 1]
    _u, _c = np.unique(_keys, return_counts=True)
    boundary_edges = int((_c == 1).sum())
    nonmanifold_edges = int((_c > 2).sum())
    texel_density = None
    if main_manifest is not None:
        texel_density = main_manifest.get("uv", {}).get("texel_density_px_per_mm", {}).get("mean")

    manifest = dict(
        schema=1,
        **{"pass": 103},
        title=f"{prefix} geometric thickness proxy (BVH inward rays) + optional curvature pseudo-height",
        asset=asset_name,
        source_mesh=args.mesh,
        source_mesh_sha256=sha256_file(args.mesh),
        source_uv=os.path.basename(uv_path),
        source_uv_sha256=sha256_file(uv_path),
        source_uv_checksum_note=uv_note,
        surface_topology=dict(boundary_edges=boundary_edges, nonmanifold_edges=nonmanifold_edges,
                              open_surface=bool(boundary_edges > 0)),
        res=res,
        dilation_px=args.dilate,
        method=dict(
            surface="open single-boundary mesh (no back side): straight inward ray rarely finds a far-side exit",
            straight_ray=dict(
                origin="p - normal*eps", direction="-normal", max_distance_m=args.ray_max,
                eps_m=args.eps, incident_face_hits="skipped (step past, up to 4 times)"),
            hemisphere_bundle=dict(
                directions="cosine-weighted golden spiral in the inward (-normal) hemisphere",
                rays_per_vertex=args.hemi_rays, max_distance_m=args.max_thickness,
                per_vertex_rotation_seed=args.seed,
                statistic="min return distance + eps"),
            filled_field=(
                "thickness_m = min(ray_m_hit, hemi_min_m_hit, max_thickness); "
                "no hit in either → bounded fallback = max_thickness (30 mm); "
                "thinness = 1 - thickness_m/max_thickness"),
            smoothing=("thickness_m is lightly smoothed after the ray query: %d uniform Laplacian "
                       "iterations (lambda 0.5) on the mesh 1-ring to remove the 32-ray min-return "
                       "salt-and-pepper; the raw field is kept as thickness_raw_m in the npz "
                       "(0 iterations disables smoothing)" % args.smooth),
            interpolation="per-vertex field → UV barycentric fill at pixel centres (same rasteriser as pass-100 UV stats)",
            dilation="Chebyshev 8-neighbour dilation of the covered values by dilation_px; outside = thick",
        ),
        parameters=dict(
            max_thickness_m=args.max_thickness, ray_max_m=args.ray_max, eps_m=args.eps,
            hemi_rays=args.hemi_rays, seed=args.seed, dilation_px=args.dilate,
            smooth_iterations=args.smooth,
            height_curv_clip=args.curv_clip, height_enabled=not args.no_height,
            encoding_raw="value = thickness_mm / 100.0 (uint16)",
            encoding_norm="value = clip(thickness_m / max_thickness, 0, 1) (uint8)",
            encoding_thinness="value = 1 - norm (uint8, exact complement)",
        ),
        uv=dict(
            uv_file=os.path.basename(uv_path),
            n_verts=int(len(pos)), n_tris=int(len(tris)), n_loops=int(len(uv)),
            uv_min=[round(float(uv[:, 0].min()), 6), round(float(uv[:, 1].min()), 6)],
            uv_max=[round(float(uv[:, 0].max()), 6), round(float(uv[:, 1].max()), 6)],
            raster_coverage_texels=int(cover.sum()),
            raster_coverage_fraction=round(float(cover.mean()), 6),
            raster_coverage_matches_pass100=bool(cov_ok),
        ),
        field_stats=fstats,
        stats=stats,
        maps=map_entries,
        auxiliary_maps=aux_entries,
        diagnostic_maps=diag_entries,
        correlations=corr,
        validation=dict(ok=bool(ok), n_checks=len(checks), n_pass=n_pass,
                        checks=checks),
        field_file=os.path.basename(field_out),
        field_file_sha256=sha256_file(field_out),
        field_file_bytes=os.path.getsize(field_out),
        notes=[
            f"{prefix} is an OPEN surface ({boundary_edges} boundary edges, no closed back side). There is "
            "no volumetric tissue depth in the scan: the literal straight inward normal ray finds a "
            f"'far-side exit' on only {100*fstats['straight_ray']['hit_fraction']:.2f} % of vertices, and "
            f"{100*fstats['straight_ray']['hits_gt_maxt_cross_patch']['fraction']:.2f} % of vertices are "
            f">{args.max_thickness*1000:.0f} mm cross-patch traversals (not anatomical thickness).",
            "thickness_m is therefore a geometric THINNESS PROXY: nearest inward-hemisphere return "
            f"(distance to the nearest opposing wall) capped at {args.max_thickness*1000:.0f} mm; "
            f"{100*fstats['fraction_at_fallback_cap']:.1f} % of vertices have no return and get the bounded "
            f"fallback = cap (after {args.smooth} smoothing iterations {100*fstats['fraction_at_cap_after_smoothing']:.1f} % "
            "are still at cap). It is not a measured tissue thickness and not a ground-truth SSS parameter.",
            "The straight-ray field is kept in the npz (ray_m/ray_hit) for audit; only "
            f"{fstats['straight_ray']['hits_le_maxt']['count']} vertices "
            f"({100*fstats['straight_ray']['hits_le_maxt']['fraction']:.2f} %) hit a wall within the cap.",
            "Aux height map is a signed-curvature pseudo-height (relief), not a metric height; it is "
            "the pass-99 curv field normalised around 0.5.",
            f"Thickness is per-vertex ({len(pos)} samples"
            + (f" → {texel_density:.2f} px/mm texel density" if texel_density else "")
            + "): fine detail below one mesh edge is interpolation only.",
            f"Maps are {res}² (same UV as the pass-100 2048/4096 map set). They are independent of, and "
            "do not modify, the pass-100 manifest or verify_scan_pbr.py.",
        ],
    )

    manifest_path = args.manifest_out or os.path.join(outdir, f"{prefix}_thickness_manifest.json")
    with open(manifest_path, "w") as f:
        json.dump(manifest, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print("MANIFEST", manifest_path, os.path.getsize(manifest_path), "bytes", flush=True)
    print("THICKNESS_SUMMARY " + json.dumps(dict(
        seconds=round(time.time() - t0, 2),
        thickness_mm=stats["thickness_mm"],
        thinness_mean=stats["thinness"]["mean"],
        straight_ray_hit_frac=fstats["straight_ray"]["hit_fraction"],
        hemi_any_hit_frac=fstats["hemisphere_bundle"]["any_hit_fraction"],
        fallback_frac=fstats["fraction_at_fallback_cap"],
        corr=corr,
    )), flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
