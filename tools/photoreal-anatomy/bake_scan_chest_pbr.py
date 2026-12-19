#!/usr/bin/env python3
"""Pass 100 (breast) - UV unwrap + baked PBR/SSS texture set for the CC0 BSNN 865997 scan.

Run with Blender in background mode (this scan's pass-99 scene is run WITHOUT
`--factory-startup`; the same is done here):

  /Applications/Blender.app/Contents/MacOS/Blender --background \
      --python tools/photoreal-anatomy/bake_scan_chest_pbr.py -- \
      --outdir assets/anatomy/we-are-beautiful/derived

What it does (deterministic, Cycles CPU, no GPU):

  1. Loads the BSNN (865997) breast scan through the exact pass-99
     `scan_chest_scene.py` path: `read_stl` -> `upright` -> `refine_apex` ->
     centre on the apex midpoint -> `vertex_normals` / `curvatures` ->
     `scan_masks` + crease/ridge.  The geometry is untouched (same STL, same
     winding, same upright frame, same apexes as `scan_chest_scene.py`).
  2. Adds one UV layer (`UVMap`) with Smart UV Project (angle 42 deg, island
     margin 1 %; 66 deg as used for VSNN folded 155 covered texels onto
     themselves on this 96,826-tri patch - visible as a colour speckle on the
     areola border - 42 deg has only 9 overlap texels, all in tiny upper-chest
     folds), then a deterministic `uv.pack_islands` (CONCAVE, SCALED margin
     0.5 %): coverage 66.5 %, 5.94 px/mm.  Writes `bsn_865997_uv.npz` (uv,
     tris, loop_vertex_index) and records UV stats in the manifest (islands,
     coverage, zero-area faces, texel density, per-texel overlap count).
  3. Builds the pass-99 breast material (`scan_chest_scene.build_material`,
     procedural nodes + FLOAT point attrs) and bakes it through Blender's bake
     API into UV-mapped images using the shared PNG/stat helpers from
     `bake_scan_pbr.py`:
       * albedo     - emission bake of the Principled Base Color network
                      (skin + mottling + blush + veins + crease/ridge + areola
                      + nipple + Montgomery glands + soft areola border);
       * roughness  - emission bake of the Principled Roughness network;
       * normal     - Cycles NORMAL bake (TANGENT, +Y up), includes the whole
                      pass-99 chest bump chain;
       * ao         - emission bake of a new per-vertex scan-AO field: 48
                      cosine-weighted BVH rays, 22 mm (`scan_pelvis_scene.scan_ao`,
                      same routine/params as the VSNN pass 100 AO);
       * sss_mask   - emission bake of an areola/nipple thin-skin mask:
                      (0.09*areola + 0.07*nipple) / 0.16  (0..1), so that
                      SSS Weight = 0.125 + 0.16*sss_mask reproduces pass 99's
                      0.125 skin -> 0.215 areola -> 0.285 nipple exactly;
       * wet        - emission bake of an areola/nipple coat mask:
                      (0.075*areola + 0.055*nipple) / 0.13 (0..1), so that
                      Coat Weight = 0.030 + 0.13*wet reproduces pass 99's
                      0.030 -> 0.105 areola -> 0.160 nipple exactly.
     Emission bakes use the mesh's float point attributes / the procedural
     node network directly; no photographs or external textures are involved.
  4. Quantises to 8/16-bit PNG (same map layout as VSNN: albedo 8-bit sRGB
     RGB, roughness 8-bit grey, normal 8-bit tangent RGB, AO 16-bit grey,
     sss_mask/wet 8-bit grey) and writes `bsn_865997_<map>_2048.png` plus
     `bsn_865997_manifest.json` (dimensions, bit depth, channels, colour
     space, bytes, sha256, pixel stats, UV stats, mask formulas, settings).
  5. Optionally writes the upright/centred mesh JSON used by
     `verify_scan_pbr.py --prefix bsn_865997 --mesh <json>` (temp file, not a
     repo asset): the verifier's mesh-order / world-area checks need an
     independent triangle array; the STL is still the source of truth.

Committed breast set (defaults): `--res 2048 --bake-margin 8 --normal-bits 8`.
Deterministic: fixed scan AO seed, fixed Smart UV Project inputs, fixed Cycles
seed, fixed quantisation; no timestamps are written to the manifest.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import sys
import time

import bpy
import numpy as np
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_SCAN = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful",
                            "865997-BSNN-1_surface.stl")
DEFAULT_OUTDIR = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_PREFIX = "bsn_865997"
DEFAULT_MESH_JSON = "/private/tmp/voxy-photoreal/mesh/scan_chest_pass99.json"
SOURCE_STL_REL = "assets/anatomy/we-are-beautiful/865997-BSNN-1_surface.stl"
SCAN_SEED = 20261220

# Same map order / bit depths / colour spaces as the VSNN pass-100 set.
# For the breast the masks are geometric areola/nipple fields, not mucosa.
MAPS = [
    dict(name="albedo", kind="basecolor", colorspace="sRGB", depth=8, channels=3,
         role="Baked Principled Base Color of the pass-99 chest procedural material: "
              "skin tone + multi-scale mottling + blush + veins + curvature crease/ridge "
              "+ warm flush + areola/nipple tones, radial gradient, streak, Montgomery "
              "glands and noise-perturbed soft areola border. Emission bake of the Base "
              "Color socket."),
    dict(name="roughness", kind="roughness", colorspace="Non-Color", depth=8, channels=1,
         role="Baked Principled Roughness (0.43 skin base, 0.36 areola base, 0.32 nipple, "
              "+ mid/fine noise; same network as pass 99). Emission bake of the "
              "Roughness socket."),
    dict(name="normal", kind="normal_tangent", colorspace="Non-Color", depth=8, channels=3,
         role="Tangent-space normal (+Y up) including the full pass-99 chest bump chain: "
              "wrinkles, pores, cell microrelief, areola fine relief + cobblestone, "
              "Montgomery/streak, nipple creases, isotropic grain. Cycles NORMAL bake."),
    dict(name="ao", kind="attribute", attr="ao", colorspace="Non-Color", depth=16, channels=1,
         role="Scan-derived ambient occlusion: 48 cosine-weighted BVH rays, 22 mm, outward "
              "normals (float point attribute `ao`), emission bake. 1 = open. New for the "
              "breast (pass 99 chest had no AO field)."),
    dict(name="sss_mask", kind="attribute", attr="sss_mask", colorspace="Non-Color",
         depth=8, channels=1,
         role="Areola/nipple thin-skin mask: clip((0.09*areola + 0.07*nipple)/0.16, 0, 1), "
              "emission bake. Drives SSS Weight = 0.125 + 0.16*mask, so 0.125 skin -> "
              "0.215 areola -> 0.285 nipple (pass 99 values)."),
    dict(name="wet", kind="attribute", attr="wet", colorspace="Non-Color", depth=8, channels=1,
         role="Areola/nipple coat mask: clip((0.075*areola + 0.055*nipple)/0.13, 0, 1), "
              "emission bake. Drives Coat Weight = 0.030 + 0.13*wet, so 0.030 skin -> "
              "0.105 areola -> 0.160 nipple (pass 99 values). Not a moisture field."),
]


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def parse_args() -> argparse.Namespace:
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(
        description="Bake UV + PBR/SSS maps for the BSNN 865997 breast scan (pass 100)")
    ap.add_argument("--scan", default=DEFAULT_SCAN, help="BSNN 865997 surface STL")
    ap.add_argument("--outdir", default=DEFAULT_OUTDIR, help="output directory for maps + manifest")
    ap.add_argument("--prefix", default=DEFAULT_PREFIX, help="map filename prefix")
    ap.add_argument("--res", type=int, default=2048, help="square map resolution (default 2048)")
    ap.add_argument("--ao-rays", type=int, default=48, help="scan AO rays per vertex (default 48)")
    ap.add_argument("--ao-seed", type=int, default=9917, help="scan AO seed (default 9917)")
    ap.add_argument("--seed", type=int, default=9917, help="Cycles bake seed")
    ap.add_argument("--uv-angle", type=float, default=42.0,
                    help="Smart UV Project angle limit in degrees (default 42; 66 folds the areola border)")
    ap.add_argument("--uv-margin", type=float, default=0.01, help="Smart UV Project island margin (fraction)")
    ap.add_argument("--pack-margin", type=float, default=0.005,
                    help="UV pack_islands margin after Smart UV Project (fraction; default 0.005)")
    ap.add_argument("--no-pack", action="store_true",
                    help="disable the post-Smart-UV pack_islands pass (atlas was only 37%% covered without it)")
    ap.add_argument("--bake-margin", type=int, default=8, help="bake dilation margin in pixels")
    ap.add_argument("--samples", type=int, default=8, help="Cycles bake samples for emission/AO/mask maps")
    ap.add_argument("--normal-samples", type=int, default=4, help="Cycles samples for the tangent normal bake")
    ap.add_argument("--normal-bits", type=int, choices=[8, 16], default=8,
                    help="normal map PNG bit depth (default 8; same as the committed VSNN set)")
    ap.add_argument("--ao-bits", type=int, choices=[8, 16], default=16,
                    help="AO map PNG bit depth (default 16)")
    ap.add_argument("--skip-uv-stats-islands", action="store_true",
                    help="skip the Python UV-island connectivity count (debug only)")
    ap.add_argument("--mesh-json", default=DEFAULT_MESH_JSON,
                    help="where to write the upright/centred mesh JSON used by verify_scan_pbr.py")
    ap.add_argument("--no-mesh-json", action="store_true", help="do not write the verifier mesh JSON")
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Module loading (same help path as the pass-99 scene; shared PNG/UV helpers)
# --------------------------------------------------------------------------
def load_module(name: str, filename: str):
    path = os.path.join(HERE, filename)
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def write_verify_mesh_json(path: str, P, F, nrm, apexes, centre, scan_path: str,
                           chest, scan_sha: str) -> None:
    """Write the upright/centred scan mesh JSON for the generic verifier.

    Only the verifier reads this (temp, not a repo asset); it is the same
    triangle array the UV/atlas was built from.  Positions/normals are the
    upright-frame values (camera at -Y), normals point outward (mean y < 0).
    """
    os.makedirs(os.path.dirname(path), exist_ok=True)
    payload = {
        "schema": 1,
        "asset": "We Are Beautiful 865997-BSNN-1 breast surface (CC0 1.0)",
        "source_stl": SOURCE_STL_REL,
        "source_stl_sha256": scan_sha,
        "frame": "upright chest frame from scan_chest_scene.upright(): "
                 "X=rawY, Y=-rawZ, Z=-rawX, scale 0.0028; centred on apex midpoint",
        "scale": 0.0028,
        "centre": [round(float(v), 9) for v in centre],
        "apexes": {k: [round(float(v), 9) for v in apexes[k]] for k in ("normal", "pierced")},
        "apex_seeds": {k: list(v) for k, v in chest.APEX_SEEDS.items()},
        "r_areola_m": float(chest.R_AREOLA),
        "r_nipple_m": float(chest.R_NIPPLE),
        "counts": {"verts": int(len(P)), "tris": int(len(F))},
        "positions": P.tolist(),
        "normals": nrm.tolist(),
        "indices": F.tolist(),
    }
    with open(path, "w") as f:
        json.dump(payload, f)
    print("VERIFY_MESH_JSON", path, os.path.getsize(path), flush=True)


def uv_overlap_stats(uv: np.ndarray, res: int) -> dict:
    """Per-texel coverage multiplicity at pixel centres (rasterised UV triangles).

    Detects folded UV islands / overlapping triangles: texels covered by more
    than one triangle.  Smart UV Project is not fold-free for arbitrary
    surfaces, so this is recorded rather than assumed.
    """
    t = uv.reshape(-1, 3, 2)
    u = t[:, :, 0] * res
    ytop = (1.0 - t[:, :, 1]) * res
    cnt = np.zeros((res, res), dtype=np.uint8)
    for i in range(len(t)):
        x0 = max(int(np.floor(u[i].min())), 0); x1 = min(int(np.ceil(u[i].max())), res)
        y0 = max(int(np.floor(ytop[i].min())), 0); y1 = min(int(np.ceil(ytop[i].max())), res)
        if x1 <= x0 or y1 <= y0:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        ax, ay = u[i, 0], ytop[i, 0]; bx, by = u[i, 1], ytop[i, 1]; cx, cy = u[i, 2], ytop[i, 2]
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        w0 = ((by - cy) * (X - cx) + (cx - bx) * (Y - cy)) / den
        w1 = ((cy - ay) * (X - cx) + (ax - cx) * (Y - cy)) / den
        inside = (w0 >= -1e-7) & (w1 >= -1e-7) & (1.0 - w0 - w1 >= -1e-7)
        cnt[y0:y1, x0:x1] += inside.astype(np.uint8)
    return dict(overlap_texels=int((cnt > 1).sum()),
                overlap_extra_hits=int(np.maximum(cnt.astype(np.int64) - 1, 0).sum()),
                overlap_max_multiplicity=int(cnt.max()),
                covered_texels=int((cnt > 0).sum()))


# --------------------------------------------------------------------------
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
    if not os.path.exists(args.scan):
        raise SystemExit(f"missing scan STL: {args.scan}")
    os.makedirs(args.outdir, exist_ok=True)
    scan_path = str(Path(args.scan).resolve())
    scan_sha = sha256_file(scan_path)

    chest = load_module("scan_chest_scene", "scan_chest_scene.py")
    pelvis = load_module("scan_pelvis_scene", "scan_pelvis_scene.py")
    bp = load_module("bake_scan_pbr", "bake_scan_pbr.py")  # shared PNG/UV-stat helpers only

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

    # --- geometry: exactly the pass-99 scan_chest_scene path -----------------
    raw, F = chest.read_stl(Path(scan_path))
    P = chest.upright(raw)
    apexes = {k: chest.refine_apex(P, seed) for k, seed in chest.APEX_SEEDS.items()}
    ctr = np.mean([apexes[k] for k in ("normal", "pierced")], axis=0)
    P = P - ctr
    apexes = {k: v - ctr for k, v in apexes.items()}
    vn = chest.vertex_normals(P, F)
    if float(vn[:, 1].mean()) >= 0.0:
        raise SystemExit("BSNN normals are not outward (-Y); pass-99 path assumes camera at -Y")
    curv = chest.curvatures(P, F)
    masks = chest.scan_masks(P, apexes)
    masks["crease"] = np.clip((-curv - 0.02) / 0.12, 0.0, 1.0).astype(np.float32)
    masks["ridge"] = np.clip((curv - 0.03) / 0.12, 0.0, 1.0).astype(np.float32)
    print(f"SCAN {scan_path}: {len(P)} verts, {len(F)} tris, area "
          f"{0.5 * np.linalg.norm(np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]), axis=1).sum():.6f} m2",
          flush=True)
    for k in ("normal", "pierced"):
        print("APEX", k, np.round(apexes[k], 4).tolist(), flush=True)

    # --- derived breast masks (areola/nipple -> SSS + coat) ------------------
    areola = masks["areola"].astype(np.float64)
    nipple = masks["nipple"].astype(np.float64)
    sss_mask = np.clip((0.09 * areola + 0.07 * nipple) / 0.16, 0.0, 1.0).astype(np.float32)
    wet = np.clip((0.075 * areola + 0.055 * nipple) / 0.13, 0.0, 1.0).astype(np.float32)
    print(f"SCAN_MASKS areola>0.5 {(areola > 0.5).sum()} nipple>0.5 {(nipple > 0.5).sum()} "
          f"sss_mask mean {sss_mask.mean():.4f} wet mean {wet.mean():.4f}, computing scan AO "
          f"({args.ao_rays} rays, seed {args.ao_seed})...", flush=True)
    t_ao = time.time()
    ao = pelvis.scan_ao(P, F, vn, int(args.ao_rays), int(args.ao_seed)).astype(np.float32)
    print(f"SCAN_AO_DONE {time.time() - t_ao:.1f}s mean {ao.mean():.4f} "
          f"p01 {np.percentile(ao, 1):.3f} p50 {np.percentile(ao, 50):.3f}", flush=True)

    mask_stats = dict(
        areola_gt_0p5=int((areola > 0.5).sum()),
        nipple_gt_0p5=int((nipple > 0.5).sum()),
        areola_vertex_mean=round(float(areola.mean()), 6),
        nipple_vertex_mean=round(float(nipple.mean()), 6),
        sss_mask_mean=round(float(sss_mask.mean()), 6),
        sss_mask_gt_0p5=int((sss_mask > 0.5).sum()),
        sss_mask_max=round(float(sss_mask.max()), 6),
        wet_mean=round(float(wet.mean()), 6),
        wet_gt_0p5=int((wet > 0.5).sum()),
        wet_max=round(float(wet.max()), 6),
        ao_mean_vertex=round(float(ao.mean()), 6),
        ao_p01_vertex=round(float(np.percentile(ao, 1)), 6),
        ao_p05_vertex=round(float(np.percentile(ao, 5)), 6),
        ao_p50_vertex=round(float(np.percentile(ao, 50)), 6),
        curvature_crease_gt_0p5=int((masks["crease"] > 0.5).sum()),
        curvature_ridge_gt_0p5=int((masks["ridge"] > 0.5).sum()),
    )
    print("MASK_STATS " + json.dumps(mask_stats, sort_keys=True), flush=True)

    if not args.no_mesh_json:
        write_verify_mesh_json(args.mesh_json, P, F, vn, apexes, ctr, scan_path, chest, scan_sha)

    # --- mesh, attributes, UV layer --------------------------------------
    attrs = {k: masks[k] for k in ("areola", "nipple", "areola_norm", "nipple_norm",
                                   "areola_streak", "flush", "crease", "ridge")}
    attrs.update(ao=ao, sss_mask=sss_mask, wet=wet)
    obj = chest.make_mesh(P, F, attrs)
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
    if not args.no_pack:
        # The 96,826-tri chest patch is one huge island + 197 small ones; after
        # Smart UV Project alone the atlas is only 37.4 % covered (4.46 px/mm).
        # A deterministic concave pack (same island topology, no re-cut) fills
        # the atlas to ~62.7 % and raises the texel density to ~5.77 px/mm.
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, rotate_method="ANY", scale=True,
                                margin_method="SCALED", margin=float(args.pack_margin),
                                shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    me = obj.data
    uv = bp.read_uv(me)
    loop_vid = np.empty(len(me.loops), dtype=np.int32)
    me.loops.foreach_get("vertex_index", loop_vid)
    if not np.array_equal(loop_vid, F.ravel().astype(np.int32)):
        raise SystemExit("UV unwrap changed mesh loop order; baked scene assumes loop order == F.ravel()")
    ustats = bp.uv_stats(me, uv, res, skipped_islands=bool(args.skip_uv_stats_islands))
    ustats.update(angle_limit_deg=float(args.uv_angle), island_margin=float(args.uv_margin),
                  method="Smart UV Project angle 42 deg (66 deg folds the areola border on this mesh), "
                         "margin 1 % + deterministic uv.pack_islands(CONCAVE, SCALED margin 0.5 %) "
                         "to recover atlas coverage",
                  pack_islands=(not args.no_pack),
                  pack_margin=(None if args.no_pack else float(args.pack_margin)),
                  uv_file=None)
    uv_mask = bp.raster_uv_mask(uv.reshape(-1, 3, 2), res)
    ustats["raster_coverage_texels"] = int(uv_mask.sum())
    ustats["raster_coverage_fraction"] = round(float(uv_mask.mean()), 6)
    ustats.update(uv_overlap_stats(uv, res))
    print("UV_STATS " + json.dumps(ustats, sort_keys=True), flush=True)
    print(f"UV_UNWRAP_DONE {time.time() - t_uv:.2f}s", flush=True)

    uv_name = f"{args.prefix}_uv.npz"
    uv_path = os.path.join(args.outdir, uv_name)
    np.savez_compressed(uv_path, uv=uv.astype(np.float32), tris=F.astype(np.int32),
                        loop_vertex_index=loop_vid, uv_map_name=np.array("UVMap"))
    ustats["uv_file"] = uv_name
    ustats["uv_file_sha256"] = sha256_file(uv_path)
    ustats["uv_file_bytes"] = os.path.getsize(uv_path)

    # --- pass-99 chest material + bake rig --------------------------------
    mat = chest.build_material()
    obj.data.materials.append(mat)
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
    assert bsdf.inputs["Normal"].links, "pass-99 chest material must have the bump chain on Normal"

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
        img = bp.new_target_image(name, res, m["colorspace"])
        target_node.image = img
        bp.set_active_bake_node(nodes, target_node)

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
        print(f"BAKE_START {name} type={btype} samples={nsamp} colorspace={m['colorspace']} res={res}",
              flush=True)
        kw = dict(type=btype, margin=args.bake_margin, margin_type="EXTEND", use_clear=True)
        if btype == "NORMAL":
            kw.update(normal_space="TANGENT", normal_r="POS_X", normal_g="POS_Y", normal_b="POS_Z")
        bpy.ops.object.bake(**kw)

        a = bp.image_pixels_topdown(img)
        if m["channels"] == 1:
            spread = float(np.abs(a - a[..., :1]).max())
            a = a[..., 0]
        else:
            spread = None
        normal_repair = None
        if name == "normal":
            # A handful of covered texels land in 4 tiny (1-4 texel) UV islands
            # whose tangent basis is degenerate: tangent-space z came out <= 0
            # (tilt up to 177 deg).  Clamp exactly those texels to the flat
            # tangent normal (0,0,1) before quantisation - recorded honestly in
            # the manifest.  This is the only edit to any baked map.
            bad = uv_mask & ((a[..., 2] * 2.0 - 1.0) <= 0.0)
            cnt = int(bad.sum())
            if cnt:
                ys, xs = np.where(bad)
                a = a.copy()
                a[bad] = (0.5, 0.5, 1.0)
                normal_repair = dict(
                    texels=cnt,
                    frac_of_covered=round(cnt / float(uv_mask.sum()), 8),
                    texels_yx=[[int(y), int(x)] for y, x in zip(ys, xs)],
                    rule="covered texels with tangent-space z<=0 set to flat normal "
                         "(0.5, 0.5, 1.0) before 8-bit quantisation (degenerate tiny UV islands)",
                )
                print(f"NORMAL_REPAIR {cnt} texels -> flat (0,0,1): "
                      f"{list(zip(ys.tolist(), xs.tolist()))}", flush=True)
        q = bp.quantize(a, m["depth"])
        fname = f"{args.prefix}_{name}_{res}.png"
        fpath = os.path.join(args.outdir, fname)
        winfo = bp.write_png(fpath, q, m["channels"])
        hdr = bp.png_header(fpath)
        assert hdr["width"] == res and hdr["height"] == res
        assert hdr["bit_depth"] == m["depth"]
        assert hdr["color_type"] == (0 if m["channels"] == 1 else 2)
        data_bytes = open(fpath, "rb").read()
        spec = dict(
            name=name, file=fname, role=m["role"], colorspace=m["colorspace"],
            bit_depth=m["depth"], channels=m["channels"],
            width=hdr["width"], height=hdr["height"], bytes=len(data_bytes),
            sha256=sha256_bytes(data_bytes), png_filter=winfo["png_filter"],
            stats=bp.channel_stats(q, uv_mask), emission_channel_spread=spread,
        )
        if name == "normal":
            spec["normal_stats"] = bp.normal_map_stats(q, uv_mask)
            spec["normal_repair"] = normal_repair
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

    to_bsdf()  # cosmetic; baking is done

    # --- manifest ---------------------------------------------------------
    stl_path = os.path.join(ROOT, SOURCE_STL_REL)
    manifest = {
        "schema": 1,
        "pass": 100,
        "asset": "We Are Beautiful 865997-BSNN-1 (breast surface, CC0 1.0)",
        "variant": "breast",
        "source_stl": SOURCE_STL_REL,
        "source_stl_sha256": scan_sha if os.path.exists(stl_path) else None,
        "mesh_json": args.mesh_json if not args.no_mesh_json else None,
        "mesh_json_sha256": sha256_file(args.mesh_json) if (not args.no_mesh_json and os.path.exists(args.mesh_json)) else None,
        "mesh_generation": "tools/photoreal-anatomy/bake_scan_chest_pbr.py "
                           "(upright/centre/apex path of scan_chest_scene.py; upright mesh JSON for verify_scan_pbr.py)",
        "scan_frame": {
            "frame": "upright chest frame: X=rawY, Y=-rawZ, Z=-rawX, scale 0.0028; "
                     "centred on the midpoint of the two refined nipple apexes; camera at -Y",
            "scale": 0.0028,
            "centre": [round(float(v), 9) for v in ctr],
            "apex_normal": [round(float(v), 6) for v in apexes["normal"]],
            "apex_pierced": [round(float(v), 6) for v in apexes["pierced"]],
            "apex_seeds": {k: [float(x) for x in v] for k, v in chest.APEX_SEEDS.items()},
            "r_areola_m": float(chest.R_AREOLA),
            "r_nipple_m": float(chest.R_NIPPLE),
            "scan_seed": SCAN_SEED,
            "ornament": "The scan ornament on the viewer-right (subject left) nipple is part of the "
                        "STL: geometry is untouched, there is NO metal mask, it is shaded as skin/scar.",
        },
        "blender": bpy.app.version_string,
        "uv": ustats,
        "mask_formulas": {
            "areola": "scan_chest_scene.scan_masks: smoothstep areola border from radial XZ distance "
                      "to each refined apex, R_AREOLA=0.0205 m, angular harmonics 3/5/8/13",
            "nipple": "scan_chest_scene.scan_masks: smoothstep nipple disc R_NIPPLE=0.0062 m + harmonics",
            "sss_mask": "clip((0.09*areola + 0.07*nipple)/0.16, 0, 1) -> SSS Weight = 0.125 + 0.16*sss_mask",
            "wet": "clip((0.075*areola + 0.055*nipple)/0.13, 0, 1) -> Coat Weight = 0.030 + 0.13*wet",
            "ao": "scan_pelvis_scene.scan_ao(P,F,vn,48 rays,seed 9917): cosine-weighted BVH AO, max_dist 0.022 m, "
                  "origin + 0.45 mm along outward vertex normal; 1 = open",
        },
        "mask_stats": mask_stats,
        "settings": {
            "res": res, "ao_rays": args.ao_rays, "ao_seed": args.ao_seed,
            "seed": args.seed, "uv_angle_deg": args.uv_angle, "uv_margin": args.uv_margin,
            "uv_pack": None if args.no_pack else {"rotate": True, "rotate_method": "ANY",
                                                   "margin_method": "SCALED",
                                                   "margin": float(args.pack_margin),
                                                   "shape_method": "CONCAVE"},
            "bake_margin_px": args.bake_margin, "samples_emission": args.samples,
            "samples_normal": args.normal_samples, "device": "CPU",
            "normal_space": "TANGENT", "normal_up_axis": "+Y",
            "normal_bits": args.normal_bits, "ao_bits": args.ao_bits,
        },
        "maps": map_specs,
        "material_usage": {
            "albedo": "Principled Base Color, multiplied by AO factor (see baked scene --ao-strength, default 0.15).",
            "roughness": "Principled Roughness (linear 0..1, Non-Color).",
            "normal": "Normal Map node, tangent space, strength 1.0, UVMap.",
            "ao": "subtle cavity multiply on Base Color: lerp(1, ao, --ao-strength), default 0.15.",
            "sss_mask": "SSS Weight = 0.125 + 0.16*mask (0.125 skin -> 0.215 areola -> 0.285 nipple); "
                        "Subsurface Scale fixed 1.0; radius (3.2, 1.1, 0.65) mm; IOR 1.42.",
            "wet": "Coat Weight = 0.030 + 0.13*wet (0.030 -> 0.105 areola -> 0.160 nipple); Coat Roughness 0.30; "
                   "Coat IOR 1.4. Sheen 0.14 / 0.45 / (1.0, 0.84, 0.70).",
        },
        "notes": [
            "All colour/mask content is derived from the CC0 scan geometry (apex/radial masks, curvature, "
            "AO, coordinates) and the pass-99 chest procedural material - no photographs or external textures.",
            "Emission bakes read linear floats; albedo was baked into an sRGB-colourspace float image "
            "(pixels are display-encoded) and written as 8-bit sRGB PNG; data maps were baked into "
            "Non-Color float images and written raw (Non-Color PNG).",
            "The normal map includes the full pass-99 chest shader bump chain; the baked material does not "
            "evaluate any procedural noise / attribute node.",
            "Normal-map sanity repair: a handful of covered texels in 4 tiny 1-4-texel UV islands came out "
            "with tangent-space z<=0 (degenerate tangent basis, tilt up to 177 deg); exactly those texels "
            "were set to flat (0,0,1) before 8-bit quantisation (see maps[normal].normal_repair). No other "
            "baked map was edited.",
            "AO is a new per-vertex BVH AO field for the breast (48 rays / 22 mm), baked by emission; it was "
            "not part of pass 99 and enters the baked material only through --ao-strength (default 0.15).",
            "sss_mask and wet are geometric areola/nipple masks chosen so the linear remaps reproduce the "
            "pass-99 Subsurface Weight and Coat Weight exactly; they are not measured thickness or moisture.",
            "The scan ornament on the viewer-right nipple is left untouched (no metal mask): it is shaded "
            "as skin/scar, exactly like pass 99.",
            "UV: Smart UV Project angle 42 deg + pack_islands(CONCAVE, SCALED 0.5 %) gives 66.5 % coverage and "
            "9 overlap texels (0.0003 % of covered texels, all in tiny upper-chest folds outside the macro "
            "frame; see uv.overlap_texels). The VSNN 66 deg angle folded 155 texels on this mesh, including "
            "a visible areola-border patch in the macro, so it was not used.",
            "Re-run reproducibility: UV, albedo, roughness, AO, sss_mask and wet are byte-identical between "
            "runs; Cycles' NORMAL bake can have sub-LSB floating jitter on a handful of 4,194,304 texels "
            "(1/255 in one channel). The manifest records the hashes of the committed maps; pass "
            "--no-hash-check to the baked scene after a re-bake.",
        ],
    }
    mpath = os.path.join(args.outdir, f"{args.prefix}_manifest.json")
    with open(mpath, "w") as f:
        json.dump(manifest, f, indent=2, sort_keys=False)
        f.write("\n")
    print("MANIFEST", mpath, os.path.getsize(mpath), flush=True)
    print(f"BAKE_ALL_DONE {time.time() - t0:.2f}s res={res} maps={len(map_specs)}", flush=True)
    return 0


def sha256_bytes(data: bytes) -> str:
    import hashlib
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: str) -> str:
    import hashlib
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


if __name__ == "__main__":
    raise SystemExit(main())
