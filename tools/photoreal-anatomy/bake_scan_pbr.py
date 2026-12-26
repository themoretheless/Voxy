#!/usr/bin/env python3
"""Pass 100 - UV unwrap + baked PBR/SSS texture set for the CC0 VSNN vulva scan.

Run with Blender in background mode:

  /Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup \
      --python tools/photoreal-anatomy/bake_scan_pbr.py -- \
      --mesh /private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json \
      --outdir assets/anatomy/we-are-beautiful/derived

What it does (deterministic, Cycles CPU, no GPU):

  1. Loads the VSNN (865997) scan mesh through `scan_pelvis_scene` helpers
     (`load_scan` + `scan_masks` + `build_mesh` + `build_material`) so the
     geometry, outward winding/normals and the scan-derived fields are the
     exact pass-99 ones.
  2. Adds a single UV layer (`UVMap`) with Smart UV Project (angle limit 66
     deg, island margin 1 %, fixed inputs -> reproducible), writes the UV
     array to `vsn_865997_uv.npz` and records UV statistics in the manifest
     (islands, coverage, zero-area faces, texel density).
  3. Builds the pass-99 procedural material and bakes it through Blender's
     bake API into UV-mapped images:
       * albedo     - emission bake of the Principled Base Color network
                      (skin + mucosa + erythema + veins + mottling + Fordyce);
       * roughness  - emission bake of the Principled Roughness network;
       * normal     - Cycles NORMAL bake (TANGENT, +Y up), includes the
                      four-layer bump chain (macro/micro wrinkle, pores, grain);
       * ao         - emission bake of the scan `ao` attribute (48-ray BVH
                      ambient occlusion, 22 mm);
       * sss_mask   - emission bake of the scan `mucosa` attribute (0..1);
       * wet        - emission bake of the scan `wet` attribute (0..1).
     Emission bakes use the mesh's float point attributes / the procedural
     node network directly; no photographs or external textures are involved.
  4. Quantises to 8/16-bit PNG and writes them as
     `vsn_865997_<map>_<res>.png` plus `vsn_865997_manifest.json` (dimensions,
     bit depth, channels, colour space, bytes, sha256, pixel stats, UV stats).

  Committed pass-100 set: `--res 2048 --bake-margin 8 --normal-bits 8`
  (albedo 8-bit sRGB RGB, normal 8-bit tangent RGB, AO 16-bit grey,
  roughness / sss_mask / wet 8-bit grey; ~10.4 MB of maps).  The standalone
  1024 trial (16-bit normal) is reproducible with
  `--res 1024 --bake-margin 4 --normal-bits 16` (~5.1 MB).

The images are written top-down and are meant to be loaded with the matching
colour space from the manifest: albedo = sRGB; all other maps = Non-Color.
The baked scene (`scan_pelvis_baked_scene.py`) reads this manifest.

Determinism: fixed seed for scan AO, fixed Smart UV Project parameters, fixed
Cycles seed, fixed pixel quantisation. No timestamps are written to the
manifest, so re-running on the same Blender build reproduces the same bytes
(verified by re-running once in pass 100).
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import struct
import sys
import time
import zlib

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"
DEFAULT_OUTDIR = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_PREFIX = "vsn_865997"
SOURCE_STL_REL = "assets/anatomy/we-are-beautiful/865997-VSNN-1_surface.stl"

# Map order is also the order written in the manifest.
# depth / channels: albedo = 8-bit sRGB RGB; normal = 16-bit RGB; AO = 16-bit
# grey; roughness / masks = 8-bit grey.  All data maps are Non-Color.
MAPS = [
    dict(name="albedo", kind="basecolor", colorspace="sRGB", depth=8, channels=3,
         role="Baked Principled Base Color of the pass-99 procedural material: "
              "skin tone + multi-scale mottling + erythema + veins + mucosa + Fordyce dots. "
              "Emission bake of the Base Color socket."),
    dict(name="roughness", kind="roughness", colorspace="Non-Color", depth=8, channels=1,
         role="Baked Principled Roughness (0.465 skin -> 0.295 mucosa -> 0.135 wet, "
              "plus mid/fine noise). Emission bake of the Roughness socket."),
    dict(name="normal", kind="normal_tangent", colorspace="Non-Color", depth=16, channels=3,
         role="Tangent-space normal (+Y up) including the pass-99 4-layer bump chain: "
              "macro wrinkles, micro wrinkles, pores, grain. Cycles NORMAL bake."),
    dict(name="ao", kind="attribute", attr="ao", colorspace="Non-Color", depth=16, channels=1,
         role="Scan-derived ambient occlusion: 48 cosine-weighted BVH rays, 22 mm, "
              "outward normals (point attribute `ao`), emission bake. 1 = open."),
    dict(name="sss_mask", kind="attribute", attr="mucosa", colorspace="Non-Color", depth=8, channels=1,
         role="Scan-derived mucosa mask (`mucosa` point attribute, 0..1), emission bake. "
              "Drives SSS weight 0.15+0.20*mask and SSS radius scale 0.85+0.45*mask."),
    dict(name="wet", kind="attribute", attr="wet", colorspace="Non-Color", depth=8, channels=1,
         role="Scan-derived wet/cavity mask (`wet` point attribute, 0..1), emission bake. "
              "Drives wet coat weight 0.035+0.22*mucosa+0.38*wet and coat roughness."),
]


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def parse_args() -> argparse.Namespace:
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(description="Bake UV + PBR/SSS maps for the VSNN 865997 vulva scan")
    ap.add_argument("--mesh", default=DEFAULT_MESH,
                    help="scan JSON from prep_scan_probe.py (VSNN / vulva-stand)")
    ap.add_argument("--outdir", default=DEFAULT_OUTDIR, help="output directory for maps + manifest")
    ap.add_argument("--prefix", default=DEFAULT_PREFIX, help="map filename prefix")
    ap.add_argument("--res", type=int, default=2048, help="square map resolution (default 2048)")
    ap.add_argument("--ao-rays", type=int, default=48, help="scan AO rays per vertex (pass 99 default 48)")
    ap.add_argument("--seed", type=int, default=9917, help="scan AO seed (pass 99 default 9917)")
    ap.add_argument("--uv-angle", type=float, default=66.0, help="Smart UV Project angle limit in degrees")
    ap.add_argument("--uv-margin", type=float, default=0.01, help="Smart UV Project island margin (fraction)")
    ap.add_argument("--bake-margin", type=int, default=8, help="bake dilation margin in pixels")
    ap.add_argument("--samples", type=int, default=8, help="Cycles bake samples for emission/AO/mask maps")
    ap.add_argument("--normal-samples", type=int, default=4, help="Cycles samples for the tangent normal bake")
    ap.add_argument("--normal-bits", type=int, choices=[8, 16], default=8,
                    help="normal map PNG bit depth (default 8; 16 is ~2.5x larger, no visible gain)")
    ap.add_argument("--ao-bits", type=int, choices=[8, 16], default=16,
                    help="AO map PNG bit depth (default 16)")
    ap.add_argument("--skip-uv-stats-islands", action="store_true",
                    help="skip the Python UV-island connectivity count (debug only)")
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Helpers
# --------------------------------------------------------------------------
def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_scan_module():
    path = os.path.join(HERE, "scan_pelvis_scene.py")
    spec = importlib.util.spec_from_file_location("scan_pelvis_scene", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["scan_pelvis_scene"] = mod
    spec.loader.exec_module(mod)
    return mod


# --------------------------------------------------------------------------
# Minimal deterministic PNG encoder (8/16-bit, 1 or 3 channels)
# --------------------------------------------------------------------------
def _png_chunk(tag: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


def _png_compress_rows(rows: np.ndarray, bpp: int) -> bytes:
    """Pick the smallest PNG scanline filter among None/Sub/Up for `rows` (H,rowbytes) u8."""
    h = rows.shape[0]
    candidates = []
    for ftype in (0, 1, 2):
        if ftype == 0:
            filt = rows
        elif ftype == 1:  # Sub: byte - left byte (bpp bytes back)
            filt = rows.copy()
            filt[:, bpp:] = rows[:, bpp:] - rows[:, :-bpp]
        else:  # Up: byte - byte above
            filt = rows.copy()
            filt[1:] = rows[1:] - rows[:-1]
        buf = bytearray()
        for y in range(h):
            buf.append(ftype)
            buf.extend(filt[y].tobytes())
        comp = zlib.compress(bytes(buf), 9)
        candidates.append((len(comp), ftype, comp))
    _, ftype, comp = min(candidates, key=lambda t: (t[0], t[1]))
    return ftype, comp


def write_png(path: str, arr: np.ndarray, channels: int) -> dict:
    """Write arr (H,W) or (H,W,3), uint8/uint16, top-down, to PNG. Returns write info."""
    arr = np.asarray(arr)
    if arr.ndim == 2:
        arr = arr[..., None]
    assert arr.shape[2] == channels, (arr.shape, channels)
    h, w = arr.shape[:2]
    if arr.dtype == np.uint16:
        bit_depth = 16
        be = np.ascontiguousarray(arr.astype(">u2"))
        rows = be.view(np.uint8).reshape(h, w * channels * 2)
    else:
        bit_depth = 8
        rows = np.ascontiguousarray(arr.astype(np.uint8)).reshape(h, w * channels)
    bpp = channels * (bit_depth // 8)
    ftype, comp = _png_compress_rows(rows, bpp)
    color_type = {1: 0, 3: 2}[channels]
    ihdr = struct.pack(">IIBBBBB", w, h, bit_depth, color_type, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + _png_chunk(b"IHDR", ihdr) + _png_chunk(b"IDAT", comp) + _png_chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)
    return dict(bytes=len(png), png_filter=("none", "sub", "up")[ftype])


def png_header(path: str) -> dict:
    """Read width/height/bit_depth/color_type from the PNG IHDR (for the manifest)."""
    with open(path, "rb") as f:
        sig = f.read(8)
        assert sig == b"\x89PNG\r\n\x1a\n"
        length = struct.unpack(">I", f.read(4))[0]
        tag = f.read(4)
        assert tag == b"IHDR" and length == 13
        w, h, bd, ct = struct.unpack(">IIBB", f.read(10))
    return dict(width=int(w), height=int(h), bit_depth=int(bd), color_type=int(ct))


# --------------------------------------------------------------------------
# UV layer + statistics
# --------------------------------------------------------------------------
def read_uv(mesh) -> np.ndarray:
    uvl = mesh.uv_layers.active
    if uvl is None:
        raise RuntimeError("no active UV layer")
    n = len(mesh.loops)
    buf = np.empty(n * 2, dtype=np.float32)
    uvl.data.foreach_get("uv", buf)
    return buf.reshape(-1, 2).astype(np.float64)


def count_uv_islands(tri_vid: np.ndarray, uv_tri: np.ndarray, tol: float = 1e-5) -> dict:
    """Connect triangles across shared mesh edges when both edge UVs match."""
    n_tris = len(tri_vid)
    parent = list(range(n_tris))

    def find(a: int) -> int:
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    def union(a: int, b: int) -> None:
        ra, rb = find(a), find(b)
        if ra != rb:
            parent[rb] = ra

    edges: dict = {}
    for ti in range(n_tris):
        for c in range(3):
            a = int(tri_vid[ti, c]); b = int(tri_vid[ti, (c + 1) % 3])
            ua = uv_tri[ti, c]; ub = uv_tri[ti, (c + 1) % 3]
            if a > b:
                a, b = b, a
                ua, ub = ub, ua
            edges.setdefault((a, b), []).append(
                (ti, float(ua[0]), float(ua[1]), float(ub[0]), float(ub[1])))
    n_seam_edges = 0
    n_boundary = 0
    for es in edges.values():
        k = len(es)
        if k == 1:
            n_boundary += 1
            continue
        matched = False
        for i in range(k):
            for j in range(i + 1, k):
                if (abs(es[i][1] - es[j][1]) < tol and abs(es[i][2] - es[j][2]) < tol
                        and abs(es[i][3] - es[j][3]) < tol and abs(es[i][4] - es[j][4]) < tol):
                    union(es[i][0], es[j][0])
                    matched = True
        if not matched:
            n_seam_edges += 1
    roots = {find(i) for i in range(n_tris)}
    sizes = {}
    for i in range(n_tris):
        r = find(i)
        sizes[r] = sizes.get(r, 0) + 1
    sv = sorted(sizes.values())
    return dict(islands=len(roots), seam_edges=n_seam_edges, boundary_edges=n_boundary,
                largest_island_tris=int(sv[-1]) if sv else 0,
                median_island_tris=int(sv[len(sv) // 2]) if sv else 0,
                islands_le_5_tris=int(sum(1 for s in sv if s <= 5)))


def uv_stats(mesh, uv: np.ndarray, res: int, skipped_islands: bool = False) -> dict:
    n_loops = len(mesh.loops)
    n_polys = len(mesh.polygons)
    loop_total = np.empty(n_polys, dtype=np.int32)
    mesh.polygons.foreach_get("loop_total", loop_total)
    loop_start = np.empty(n_polys, dtype=np.int32)
    mesh.polygons.foreach_get("loop_start", loop_start)
    loop_vid = np.empty(n_loops, dtype=np.int32)
    mesh.loops.foreach_get("vertex_index", loop_vid)
    if not (np.all(loop_total == 3) and np.all(loop_start == np.arange(n_polys, dtype=np.int32) * 3)):
        raise RuntimeError("UV stats assume a fully triangulated mesh with sequential loops")
    tri_vid = loop_vid.reshape(-1, 3)
    uv_tri = uv.reshape(-1, 3, 2)
    e1 = uv_tri[:, 1] - uv_tri[:, 0]
    e2 = uv_tri[:, 2] - uv_tri[:, 0]
    uv_area = 0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0])

    v = mesh.vertices
    co = np.empty(len(v) * 3, dtype=np.float32)
    v.foreach_get("co", co)
    co = co.reshape(-1, 3).astype(np.float64)
    p = co[tri_vid]
    wa = 0.5 * np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)

    # texel density: pixels per millimetre = sqrt(uv_area / world_area_mm2) * res
    wam2 = np.maximum(wa * 1e6, 1e-18)
    td = np.sqrt(uv_area / wam2) * res
    order = np.argsort(td)
    td_s = td[order]

    def pct(a_: np.ndarray, q: float) -> float:
        return round(float(a_[min(len(a_) - 1, max(0, int(round(q * (len(a_) - 1)))))]), 6)

    stats = dict(
        uv_layer=mesh.uv_layers.active.name,
        n_verts=int(len(mesh.vertices)), n_tris=int(n_polys), n_loops=int(n_loops),
        uv_min=[round(float(uv[:, 0].min()), 6), round(float(uv[:, 1].min()), 6)],
        uv_max=[round(float(uv[:, 0].max()), 6), round(float(uv[:, 1].max()), 6)],
        uv_in_unit_square=bool(uv.min() >= 0.0 and uv.max() <= 1.0),
        uv_area_sum=round(float(uv_area.sum()), 6),
        uv_area_min=round(float(uv_area.min()), 12),
        uv_area_median=round(float(np.median(uv_area)), 12),
        uv_zero_area_count=int((uv_area <= 1e-12).sum()),
        uv_degenerate_below_1e_10=int((uv_area < 1e-10).sum()),
        world_area_m2=round(float(wa.sum()), 8),
        world_zero_area_count=int((wa <= 1e-12).sum()),
        texel_density_px_per_mm=dict(
            mean=round(float(res * np.sqrt(uv_area.sum() / wa.sum()) / 1000.0), 4),
            p05=pct(td_s, 0.05), p50=pct(td_s, 0.50), p95=pct(td_s, 0.95),
            min=round(float(td.min()), 4), max=round(float(td.max()), 4),
        ),
        uv_total_vs_world_area_ratio=round(float(uv_area.sum() / max(wa.sum(), 1e-18)), 4),
    )
    if not skipped_islands:
        stats.update(count_uv_islands(tri_vid, uv_tri))
    return stats


# --------------------------------------------------------------------------
# Baking
# --------------------------------------------------------------------------
def new_target_image(name: str, res: int, colorspace: str):
    img = bpy.data.images.new("__bake_" + name, res, res, alpha=False, float_buffer=True)
    img.colorspace_settings.name = colorspace
    return img


def set_active_bake_node(nodes, node):
    for n in nodes:
        n.select = False
    node.select = True
    nodes.active = node


def image_pixels_topdown(img) -> np.ndarray:
    """Read Blender pixels (bottom-up, RGBA) and return (H, W, 3) top-down float32."""
    w, h = img.size
    buf = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(buf)
    a = buf.reshape(h, w, 4)[::-1, :, :3].copy()
    return a


def quantize(a: np.ndarray, depth: int, bias: float = 0.0) -> np.ndarray:
    """Round `a` (0..1 float) to `depth` bits, optionally biasing the .5 threshold."""
    x = np.clip(a, 0.0, 1.0)
    scale = 255.0 if depth == 8 else 65535.0 if depth == 16 else None
    if scale is None:
        raise ValueError(depth)
    q = np.floor(x * scale + 0.5 + bias)
    q = np.clip(q, 0.0, scale)
    return q.astype(np.uint8 if depth == 8 else np.uint16)


def raster_uv_mask(uv_tri: np.ndarray, res: int) -> np.ndarray:
    """Rasterise UV triangles at pixel centres -> (res,res) top-down bool coverage mask."""
    mask = np.zeros((res, res), dtype=bool)
    u = uv_tri[:, :, 0] * res
    ytop = (1.0 - uv_tri[:, :, 1]) * res
    for t in range(len(uv_tri)):
        x0 = max(int(np.floor(u[t].min())), 0); x1 = min(int(np.ceil(u[t].max())), res)
        y0 = max(int(np.floor(ytop[t].min())), 0); y1 = min(int(np.ceil(ytop[t].max())), res)
        if x1 <= x0 or y1 <= y0:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        ax, ay = u[t, 0], ytop[t, 0]; bx, by = u[t, 1], ytop[t, 1]; cx, cy = u[t, 2], ytop[t, 2]
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        w0 = ((by - cy) * (X - cx) + (cx - bx) * (Y - cy)) / den
        w1 = ((cy - ay) * (X - cx) + (ax - cx) * (Y - cy)) / den
        inside = (w0 >= -1e-7) & (w1 >= -1e-7) & (1.0 - w0 - w1 >= -1e-7)
        mask[y0:y1, x0:x1] |= inside
    return mask


def channel_stats(q: np.ndarray, mask: np.ndarray) -> dict:
    """Pixel statistics over UV-covered texels only (not the empty UV background)."""
    f = q.astype(np.float64) / (65535.0 if q.dtype == np.uint16 else 255.0)
    if f.ndim == 2:
        f = f[..., None]
    sel = f[mask]
    if sel.size == 0:
        raise RuntimeError("empty UV coverage mask")
    out = dict(covered_texels=int(mask.sum()), covered_fraction=round(float(mask.mean()), 6))
    chans = []
    for c in range(sel.shape[1]):
        v = sel[:, c]
        chans.append(dict(min=round(float(v.min()), 6), max=round(float(v.max()), 6),
                          mean=round(float(v.mean()), 6),
                          p01=round(float(np.percentile(v, 1)), 6),
                          p50=round(float(np.percentile(v, 50)), 6),
                          p99=round(float(np.percentile(v, 99)), 6)))
    if sel.shape[1] == 1:
        out.update(chans[0])
    else:
        out["channels"] = chans
        out["mean_rgb"] = [c["mean"] for c in chans]
    return out


def normal_map_stats(q: np.ndarray, mask: np.ndarray) -> dict:
    """Validity diagnostics for a tangent-space normal map (decoded to [-1,1])."""
    scale = 65535.0 if q.dtype == np.uint16 else 255.0
    f = q[mask].astype(np.float64) / scale
    n = f * 2.0 - 1.0
    ln = np.linalg.norm(n, axis=1)
    nz = n[:, 2]
    ang = np.degrees(np.arccos(np.clip(nz / np.maximum(ln, 1e-9), -1.0, 1.0)))
    return dict(
        mean_vector=[round(float(v), 5) for v in n.mean(0)],
        mean_length=round(float(ln.mean()), 5),
        length_min=round(float(ln.min()), 5), length_max=round(float(ln.max()), 5),
        frac_length_outside_0p98_1p02=round(float(((ln < 0.98) | (ln > 1.02)).mean()), 5),
        frac_z_negative=round(float((nz <= 0.0).mean()), 6),
        mean_tilt_deg=round(float(ang.mean()), 3),
        p50_tilt_deg=round(float(np.percentile(ang, 50)), 3),
        p99_tilt_deg=round(float(np.percentile(ang, 99)), 3),
        max_tilt_deg=round(float(ang.max()), 3),
    )


def main() -> int:
    t0 = time.time()
    args = parse_args()
    res = int(args.res)
    for m in MAPS:
        if m["name"] == "normal":
            m["depth"] = int(args.normal_bits)
        elif m["name"] == "ao":
            m["depth"] = int(args.ao_bits)
    if res < 64 or res > 8192:
        raise SystemExit("--res out of range")
    os.makedirs(args.outdir, exist_ok=True)
    if not os.path.exists(args.mesh):
        raise SystemExit(
            f"missing scan mesh: {args.mesh}\n"
            "Generate it first:\n"
            "  /Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3 "
            "tools/photoreal-anatomy/prep_scan_probe.py --scan vulva-stand --out <mesh.json>")

    sp = load_scan_module()

    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.use_denoising = False
    sc.cycles.use_adaptive_sampling = False  # bake determinism: fixed sample count per texel
    sc.cycles.seed = args.seed
    sc.cycles.use_animated_seed = False
    if hasattr(sc.render, "bake"):
        sc.render.bake.use_selected_to_active = False
        sc.render.bake.margin = args.bake_margin
        sc.render.bake.margin_type = "EXTEND"
        sc.render.bake.use_clear = True
        sc.render.bake.target = "IMAGE_TEXTURES"
        sc.render.bake.normal_space = "TANGENT"
        sc.render.bake.normal_r = "POS_X"; sc.render.bake.normal_g = "POS_Y"; sc.render.bake.normal_b = "POS_Z"

    data, pos, nrm, tris, flipped = sp.load_scan(args.mesh)
    print(f"SCAN {args.mesh}: {len(pos)} verts, {len(tris)} tris, flipped_normals={flipped}", flush=True)
    fields = sp.scan_masks(pos, nrm, tris, args.ao_rays, args.seed)
    print("MASKSTATS " + json.dumps({
        "ao_p05": round(float(np.percentile(fields["ao"], 5)), 3),
        "mucosa_gt05": int((fields["mucosa"] > 0.5).sum()),
        "wet_gt05": int((fields["wet"] > 0.5).sum()),
        "mucosa_sum": round(float(fields["mucosa"].sum()), 1),
    }), flush=True)

    # --- mesh, attributes, UV layer --------------------------------------
    obj = sp.build_mesh(pos, nrm, tris)
    for name in ("mucosa", "wet", "erythema", "ao", "curv"):
        sp.set_float_attr(obj.data, name, fields[name])

    me = obj.data
    me.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    t_uv = time.time()
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(
        angle_limit=float(np.radians(args.uv_angle)),
        margin_method="SCALED",
        island_margin=float(args.uv_margin),
        area_weight=0.0,
        correct_aspect=True,
        scale_to_bounds=False,
    )
    bpy.ops.object.mode_set(mode="OBJECT")
    me = obj.data
    uv = read_uv(me)
    ustats = uv_stats(me, uv, res, skipped_islands=bool(args.skip_uv_stats_islands))
    ustats.update(angle_limit_deg=float(args.uv_angle), island_margin=float(args.uv_margin),
                  method="Smart UV Project (operator defaults, angle_limit/margin fixed)",
                  uv_file=None)
    uv_mask = raster_uv_mask(uv.reshape(-1, 3, 2), res)
    ustats["raster_coverage_texels"] = int(uv_mask.sum())
    ustats["raster_coverage_fraction"] = round(float(uv_mask.mean()), 6)
    print("UV_STATS " + json.dumps(ustats, sort_keys=True), flush=True)
    print(f"UV_UNWRAP_DONE {time.time() - t_uv:.2f}s", flush=True)

    uv_name = f"{args.prefix}_uv.npz"
    uv_path = os.path.join(args.outdir, uv_name)
    loop_vid = np.empty(len(me.loops), dtype=np.int32)
    me.loops.foreach_get("vertex_index", loop_vid)
    np.savez_compressed(uv_path, uv=uv.astype(np.float32), tris=tris.astype(np.int32),
                        loop_vertex_index=loop_vid, uv_map_name=np.array("UVMap"))
    ustats["uv_file"] = uv_name
    ustats["uv_file_sha256"] = sha256_file(uv_path)
    ustats["uv_file_bytes"] = os.path.getsize(uv_path)

    # --- procedural pass-99 material -------------------------------------
    mat = sp.build_material(obj, fields)
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    out = next(n for n in nodes if n.type == "OUTPUT_MATERIAL")
    emit = nodes.new("ShaderNodeEmission")
    emit.name = "__bake_emit"
    emit.inputs["Strength"].default_value = 1.0
    emit.location = (1700, -500)

    src = {
        "basecolor": bsdf.inputs["Base Color"].links[0].from_socket,
        "roughness": bsdf.inputs["Roughness"].links[0].from_socket,
    }
    assert bsdf.inputs["Normal"].links, "pass-99 material must have the bump chain on Normal"

    attr_nodes = {}
    for m in MAPS:
        if m["kind"] == "attribute":
            an = nodes.new("ShaderNodeAttribute")
            an.attribute_name = m["attr"]
            an.name = "__bake_attr_" + m["attr"]
            attr_nodes[m["name"]] = an

    target_node = nodes.new("ShaderNodeTexImage")
    target_node.name = "__bake_target"
    target_node.interpolation = "Linear"
    target_node.extension = "EXTEND"
    target_node.location = (1700, 500)

    def to_emit(sock):
        links.new(sock, emit.inputs["Color"])
        links.new(emit.outputs[0], out.inputs["Surface"])

    def to_bsdf():
        links.new(bsdf.outputs[0], out.inputs["Surface"])

    map_specs = []
    for m in MAPS:
        name = m["name"]
        img = new_target_image(name, res, m["colorspace"])
        target_node.image = img
        set_active_bake_node(nodes, target_node)

        ts = time.time()
        if m["kind"] == "basecolor":
            to_emit(src["basecolor"]); btype = "EMIT"; nsamp = args.samples
        elif m["kind"] == "roughness":
            to_emit(src["roughness"]); btype = "EMIT"; nsamp = args.samples
        elif m["kind"] == "normal_tangent":
            to_bsdf(); btype = "NORMAL"; nsamp = args.normal_samples
        elif m["kind"] == "attribute":
            to_emit(attr_nodes[name].outputs["Fac"]); btype = "EMIT"; nsamp = args.samples
        else:
            raise ValueError(m["kind"])

        sc.cycles.samples = nsamp
        print(f"BAKE_START {name} type={btype} samples={nsamp} colorspace={m['colorspace']} res={res}", flush=True)
        kw = dict(type=btype, margin=args.bake_margin, margin_type="EXTEND", use_clear=True)
        if btype == "NORMAL":
            kw.update(normal_space="TANGENT", normal_r="POS_X", normal_g="POS_Y", normal_b="POS_Z")
        bpy.ops.object.bake(**kw)

        a = image_pixels_topdown(img)
        if m["channels"] == 1:
            # Grayscale emission: all channels should agree; keep R and record spread.
            spread = float(np.abs(a - a[..., :1]).max())
            a = a[..., 0]
        else:
            spread = None
        q = quantize(a, m["depth"])
        fname = f"{args.prefix}_{name}_{res}.png"
        fpath = os.path.join(args.outdir, fname)
        winfo = write_png(fpath, q, m["channels"])
        hdr = png_header(fpath)
        assert hdr["width"] == res and hdr["height"] == res
        assert hdr["bit_depth"] == m["depth"]
        assert hdr["color_type"] == (0 if m["channels"] == 1 else 2)
        data_bytes = open(fpath, "rb").read()
        spec = dict(
            name=name, file=fname, role=m["role"], colorspace=m["colorspace"],
            bit_depth=m["depth"], channels=m["channels"],
            width=hdr["width"], height=hdr["height"], bytes=len(data_bytes),
            sha256=sha256_bytes(data_bytes), png_filter=winfo["png_filter"],
            stats=channel_stats(q, uv_mask), emission_channel_spread=spread,
        )
        if name == "normal":
            spec["normal_stats"] = normal_map_stats(q, uv_mask)
        if name == "albedo":
            luma = (0.2126 * q[..., 0].astype(np.float64) + 0.7152 * q[..., 1].astype(np.float64)
                    + 0.0722 * q[..., 2].astype(np.float64)) / 255.0
            spec["luma_stats"] = dict(mean=round(float(luma[uv_mask].mean()), 6),
                                      p10=round(float(np.percentile(luma[uv_mask], 10)), 6),
                                      p50=round(float(np.percentile(luma[uv_mask], 50)), 6),
                                      p90=round(float(np.percentile(luma[uv_mask], 90)), 6))
        map_specs.append(spec)
        print("BAKE_DONE " + json.dumps({k: spec[k] for k in
              ("name", "file", "bytes", "sha256", "bit_depth", "channels")}, sort_keys=True)
              + f" seconds={time.time() - ts:.2f} stats=" + json.dumps(spec["stats"]), flush=True)
        bpy.data.images.remove(img)

    # restore BSDF output (cosmetic, baking is done)
    to_bsdf()

    # --- manifest ---------------------------------------------------------
    stl_path = os.path.join(ROOT, SOURCE_STL_REL)
    manifest = {
        "schema": 1,
        "pass": 100,
        "asset": "We Are Beautiful 865997-VSNN-1 (standing vulva surface, CC0 1.0)",
        "source_stl": SOURCE_STL_REL,
        "source_stl_sha256": sha256_file(stl_path) if os.path.exists(stl_path) else None,
        "mesh_json": args.mesh,
        "mesh_json_sha256": sha256_file(args.mesh),
        "mesh_generation": "tools/photoreal-anatomy/prep_scan_probe.py --scan vulva-stand --out <mesh_json>",
        "blender": bpy.app.version_string,
        "uv": ustats,
        "settings": {
            "res": res, "ao_rays": args.ao_rays, "seed": args.seed,
            "uv_angle_deg": args.uv_angle, "uv_margin": args.uv_margin,
            "bake_margin_px": args.bake_margin, "samples_emission": args.samples,
            "samples_normal": args.normal_samples, "device": "CPU",
            "normal_space": "TANGENT", "normal_up_axis": "+Y",
        },
        "maps": map_specs,
        "material_usage": {
            "albedo": "Principled Base Color, multiplied by AO factor (see baked scene --ao-strength).",
            "roughness": "Principled Roughness (linear 0..1, Non-Color).",
            "normal": "Normal Map node, tangent space, strength 1.0, UVMap.",
            "ao": "used as a subtle cavity multiply on Base Color: lerp(1, ao, --ao-strength), default 0.15.",
            "sss_mask": "SSS Weight = 0.15 + 0.20*mask; Subsurface Scale = 0.85 + 0.45*mask; "
                        "Coat Weight = 0.035 + 0.22*mask + 0.38*wet.",
            "wet": "Coat Weight += 0.38*wet; Coat Roughness = 0.29 - 0.10*sss_mask - 0.11*wet.",
        },
        "notes": [
            "All colour/mask content is derived from the CC0 scan geometry (AO, curvature, "
            "coordinates) and the pass-99 procedural material - no photographs or external textures.",
            "Emission bakes read linear floats; albedo was baked into an sRGB-colourspace float image "
            "(pixels are display-encoded) and written as 8-bit sRGB PNG; data maps were baked into "
            "Non-Color float images and written raw (Non-Color PNG).",
            "The normal map includes the pass-99 shader bump chain; the baked material does not "
            "evaluate any procedural noise / attribute node.",
            "AO is the scan-derived 48-ray / 22 mm vertex-AO field used by pass 99, not a new "
            "ray-traced AO pass; per-texel detail is UV interpolation + 8x AA.",
            "Re-run reproducibility: UV, albedo, roughness, AO, sss_mask and wet are byte-identical "
            "between runs; Cycles' NORMAL bake has sub-LSB floating jitter on 3-4 of 4,194,304 "
            "texels (1/255 in one channel), so the normal hash may differ between re-bakes. "
            "The manifest records the hashes of the committed maps; pass --no-hash-check to the "
            "baked scene after a re-bake.",
        ],
    }
    mpath = os.path.join(args.outdir, f"{args.prefix}_manifest.json")
    with open(mpath, "w") as f:
        json.dump(manifest, f, indent=2, sort_keys=False)
        f.write("\n")
    print("MANIFEST", mpath, os.path.getsize(mpath), flush=True)
    print(f"BAKE_ALL_DONE {time.time() - t0:.2f}s res={res} maps={len(map_specs)}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
