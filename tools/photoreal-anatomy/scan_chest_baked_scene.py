#!/usr/bin/env python3
"""Pass 100 (breast) - Cycles look-dev for the BSNN scan from the baked PBR/SSS map set.

Baked counterpart of `scan_chest_scene.py` (pass 99).  Geometry, upright
frame, apex centring, camera positions, lights, world, DOF, hair system,
render settings and post settings are the pass-99 ones; only the skin
surfacing changes: instead of the procedural node network + Attribute masks +
bump chain, the material is built purely from the UV-mapped maps written by
`bake_scan_chest_pbr.py`:

  albedo     -> Principled Base Color, optionally multiplied by AO
  roughness  -> Principled Roughness
  normal     -> Normal Map (tangent space, UVMap) -> Principled Normal
  ao         -> subtle cavity multiply on Base Color: lerp(1, ao, --ao-strength)
  sss_mask   -> SSS Weight = 0.125 + 0.16*mask (pass-99: 0.125/0.215/0.285)
                Subsurface Scale fixed 1.0; radius (3.2, 1.1, 0.65) mm
  wet        -> Coat Weight = 0.030 + 0.13*wet (pass-99: 0.030/0.105/0.160)
                Coat Roughness 0.30; Coat IOR 1.4; Sheen 0.14 / 0.45 / (1, .84, .70)

No procedural scan masks, no Attribute/noise/Voronoi/bump nodes are evaluated
in the surface path - the shader node tree is asserted to contain image
textures + arithmetic only (MATERIAL_AUDIT).  UVs are loaded from
`bsn_865997_uv.npz` (the exact UV array used for baking), never re-unwrapped.
The scan ornament on the viewer-right nipple is untouched and shaded as skin
(no metal mask), exactly like pass 99.

Usage (from the repo root; raw 16-bit PNG output, post-process separately):

  BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
  $BLENDER --background --python tools/photoreal-anatomy/scan_chest_baked_scene.py -- \
      --view macro --out /private/tmp/voxy-photoreal/renders/scan_breast_pass100_baked_macro_raw.png \
      --resx 1200 --resy 1500 --samples 64

Then post-process exactly like pass 99:
  --exposure 1.00 --contrast 1.20 --saturation 1.14 --warmth 0.008 \
  --vignette 0.22 --grain 0.008 --sharpen 0.45 --bloom 0.08
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import sys
import time
from pathlib import Path

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_SCAN = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful",
                            "865997-BSNN-1_surface.stl")
DEFAULT_MAPS = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_OUT = "/private/tmp/voxy-photoreal/renders/scan_breast_pass100_baked_macro_raw.png"
DEFAULT_HDRI = os.path.join(ROOT, "assets", "hdr", "studio_small_03_1k.hdr")
PREFIX = "bsn_865997"

# Maps that must exist in the manifest for the baked material.
REQUIRED_MAPS = ("albedo", "roughness", "normal", "ao", "sss_mask", "wet")

ALLOWED_NODE_TYPES = {
    "OUTPUT_MATERIAL", "BSDF_PRINCIPLED", "TEX_IMAGE", "UVMAP", "MIX_RGB",
    "MATH", "NORMAL_MAP", "SEPARATE_COLOR",
}
FORBIDDEN_NODE_TYPES = {
    "ATTRIBUTE", "TEX_NOISE", "TEX_VORONOI", "TEX_COORD", "TEX_WAVE",
    "TEX_GRADIENT", "TEX_MUSGRAVE", "TEX_MAGIC", "TEX_BRICK", "TEX_CHECKER",
    "VALTORGB", "BUMP",
}


def load_module(name: str, filename: str):
    path = os.path.join(HERE, filename)
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_args() -> argparse.Namespace:
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser(
        description="Baked PBR/SSS Cycles look-dev for the BSNN breast scan (pass 100)")
    # geometry / maps
    ap.add_argument("--scan", default=DEFAULT_SCAN)
    ap.add_argument("--maps-dir", default=DEFAULT_MAPS)
    ap.add_argument("--prefix", default=PREFIX)
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--summary-json", default=None,
                    help="optional path to save the BAKED_SCENE_SUMMARY JSON")
    ap.add_argument("--no-hash-check", action="store_true",
                    help="skip sha256 verification of the map files against the manifest")
    # same camera / render surface as scan_chest_scene.py
    ap.add_argument("--view", choices=["wide", "threeq", "macro", "macro_pierced"], default="macro")
    ap.add_argument("--resx", type=int, default=1200)
    ap.add_argument("--resy", type=int, default=1500)
    ap.add_argument("--samples", type=int, default=64)
    ap.add_argument("--seed", type=int, default=20261220)
    ap.add_argument("--exposure", type=float, default=0.0)
    ap.add_argument("--no-dof", action="store_true")
    ap.add_argument("--no-hair", action="store_true")
    ap.add_argument("--hair-scale", type=float, default=1.0)
    ap.add_argument("--hdri", default=DEFAULT_HDRI)
    # baked-material parameters (defaults reproduce the pass-99 values)
    ap.add_argument("--ao-strength", type=float, default=0.15,
                    help="cavity multiply of Base Color: lerp(1, ao, strength); 0 = off")
    ap.add_argument("--sss-weight-min", type=float, default=0.125)
    ap.add_argument("--sss-weight-max", type=float, default=0.285)
    ap.add_argument("--sss-radius-min", type=float, default=1.0,
                    help="Subsurface Scale at sss_mask=0 (pass 99: 1.0)")
    ap.add_argument("--sss-radius-max", type=float, default=1.0,
                    help="Subsurface Scale at sss_mask=1 (pass 99: 1.0)")
    ap.add_argument("--normal-strength", type=float, default=1.0)
    ap.add_argument("--coat-base", type=float, default=0.030)
    ap.add_argument("--coat-wet", type=float, default=0.13)
    ap.add_argument("--coat-roughness", type=float, default=0.30)
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Baked material (image textures only; no procedural scan masks)
# --------------------------------------------------------------------------
def build_baked_material(obj, maps_dir: str, manifest: dict, args):
    """Build the fully texture-driven Principled material and audit its node tree."""
    nts = {m["name"]: m for m in manifest["maps"]}

    mat = bpy.data.materials.new("ScanBreastBakedPBR")
    mat.use_nodes = True
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial"); out.location = (1500, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled"); bsdf.location = (1150, 0)
    bsdf.subsurface_method = "RANDOM_WALK_SKIN"
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    uvnode = nodes.new("ShaderNodeUVMap"); uvnode.uv_map = "UVMap"; uvnode.location = (-1700, 300)

    tex = {}
    for i, name in enumerate(REQUIRED_MAPS):
        ms = nts[name]
        path = os.path.join(maps_dir, ms["file"])
        img = bpy.data.images.load(path, check_existing=True)
        img.colorspace_settings.name = ms["colorspace"]
        tn = nodes.new("ShaderNodeTexImage")
        tn.name = "TEX_" + name
        tn.label = name
        tn.image = img
        tn.interpolation = "Linear"
        tn.extension = "EXTEND"
        tn.location = (-1450, 500 - i * 260)
        links.new(uvnode.outputs["UV"], tn.inputs["Vector"])
        tex[name] = tn

    def math(op, a, b, loc, clamp=False):
        n = nodes.new("ShaderNodeMath")
        n.operation = op
        n.use_clamp = clamp
        n.location = loc
        for i, v in enumerate((a, b)):
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = float(v)
            else:
                links.new(v, n.inputs[i])
        return n

    def scalar(name):
        """Separate the red channel of an image texture (all scalar maps are grey)."""
        sep = nodes.new("ShaderNodeSeparateColor")
        sep.location = (-1150, 500 - REQUIRED_MAPS.index(name) * 260)
        links.new(tex[name].outputs["Color"], sep.inputs["Color"])
        return sep.outputs["Red"]

    sss = scalar("sss_mask")
    wet = scalar("wet")
    ao = scalar("ao")

    # --- Base Color: albedo * lerp(1, ao, ao_strength) -------------------
    mix_ao = nodes.new("ShaderNodeMixRGB")
    mix_ao.blend_type = "MULTIPLY"
    mix_ao.name = "AoMultiply"
    mix_ao.location = (500, 400)
    mix_ao.inputs["Fac"].default_value = float(args.ao_strength)
    links.new(tex["albedo"].outputs["Color"], mix_ao.inputs["Color1"])
    links.new(tex["ao"].outputs["Color"], mix_ao.inputs["Color2"])
    links.new(mix_ao.outputs["Color"], bsdf.inputs["Base Color"])

    # --- Roughness --------------------------------------------------------
    links.new(tex["roughness"].outputs["Color"], bsdf.inputs["Roughness"])

    # --- Tangent normal map ----------------------------------------------
    nm = nodes.new("ShaderNodeNormalMap")
    nm.space = "TANGENT"
    nm.uv_map = "UVMap"
    nm.inputs["Strength"].default_value = float(args.normal_strength)
    nm.location = (500, -350)
    links.new(tex["normal"].outputs["Color"], nm.inputs["Color"])
    links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])

    # --- SSS weight + radius scale driven by the baked areola/nipple mask --
    w = math("MULTIPLY", sss, args.sss_weight_max - args.sss_weight_min, (300, 250))
    w = math("ADD", w.outputs[0], args.sss_weight_min, (450, 250), clamp=True)
    links.new(w.outputs[0], bsdf.inputs["Subsurface Weight"])
    rs = math("MULTIPLY", sss, args.sss_radius_max - args.sss_radius_min, (300, 100))
    rs = math("ADD", rs.outputs[0], args.sss_radius_min, (450, 100), clamp=True)
    links.new(rs.outputs[0], bsdf.inputs["Subsurface Scale"])
    bsdf.inputs["Subsurface Radius"].default_value = (0.0032, 0.0011, 0.00065)

    # --- coat: 0.030 + 0.13*wet (pass-99 areola/nipple Coat Weight) -------
    cw = math("MULTIPLY", wet, args.coat_wet, (300, -80))
    cw = math("ADD", cw.outputs[0], args.coat_base, (450, -80), clamp=True)
    links.new(cw.outputs[0], bsdf.inputs["Coat Weight"])
    bsdf.inputs["Coat Roughness"].default_value = float(args.coat_roughness)
    bsdf.inputs["Coat IOR"].default_value = 1.4

    # --- fixed Principled constants from pass 99 --------------------------
    bsdf.inputs["IOR"].default_value = 1.42
    bsdf.inputs["Specular IOR Level"].default_value = 0.38
    bsdf.inputs["Sheen Weight"].default_value = 0.14
    bsdf.inputs["Sheen Roughness"].default_value = 0.45
    bsdf.inputs["Sheen Tint"].default_value = (1.0, 0.84, 0.70, 1.0)

    # --- audit: the surface path must be image + arithmetic only ----------
    types = sorted({n.type for n in nodes})
    forbidden = sorted({n.type for n in nodes if n.type in FORBIDDEN_NODE_TYPES})
    assert not forbidden, f"procedural nodes in baked surface path: {forbidden}"
    assert not (set(types) - ALLOWED_NODE_TYPES), f"unexpected nodes: {set(types) - ALLOWED_NODE_TYPES}"
    image_nodes = [n.name for n in nodes if n.type == "TEX_IMAGE"]
    audit = dict(
        node_type_counts={t: sum(1 for n in nodes if n.type == t) for t in types},
        image_nodes=image_nodes,
        image_files={n.name: os.path.basename(n.image.filepath) for n in nodes if n.type == "TEX_IMAGE"},
        has_attribute_node=any(n.type == "ATTRIBUTE" for n in nodes),
        has_noise_or_voronoi=any(n.type in ("TEX_NOISE", "TEX_VORONOI") for n in nodes),
        has_bump_node=any(n.type == "BUMP" for n in nodes),
        uv_node_map=uvnode.uv_map,
        material_name=mat.name,
    )

    obj.data.materials.append(mat)
    return mat, audit


# --------------------------------------------------------------------------
def main() -> int:
    t0 = time.time()
    args = parse_args()
    if not os.path.exists(args.scan):
        raise SystemExit(f"missing scan STL: {args.scan}")
    manifest_path = os.path.join(args.maps_dir, f"{args.prefix}_manifest.json")
    if not os.path.exists(manifest_path):
        raise SystemExit(f"missing bake manifest: {manifest_path} (run bake_scan_chest_pbr.py first)")
    manifest = json.load(open(manifest_path))
    maps_by_name = {m["name"]: m for m in manifest["maps"]}
    missing = [n for n in REQUIRED_MAPS if n not in maps_by_name]
    if missing:
        raise SystemExit(f"manifest lacks maps: {missing}")
    for n in REQUIRED_MAPS:
        p = os.path.join(args.maps_dir, maps_by_name[n]["file"])
        if not os.path.exists(p):
            raise SystemExit(f"missing map file: {p}")
        if not args.no_hash_check:
            got = sha256_file(p)
            if got != maps_by_name[n]["sha256"]:
                raise SystemExit(f"sha256 mismatch for {p}: {got} != {maps_by_name[n]['sha256']}")
    print("MAPS_VERIFIED", len(REQUIRED_MAPS), "maps", args.maps_dir, flush=True)

    chest = load_module("scan_chest_scene", "scan_chest_scene.py")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0

    # --- geometry: exactly the pass-99 scan_chest_scene upright path ------
    raw, F = chest.read_stl(Path(args.scan))
    P = chest.upright(raw)
    apexes = {k: chest.refine_apex(P, seed) for k, seed in chest.APEX_SEEDS.items()}
    ctr = np.mean([apexes[k] for k in ("normal", "pierced")], axis=0)
    P = P - ctr
    apexes = {k: v - ctr for k, v in apexes.items()}
    print(f"SCAN {args.scan}: {len(P)} verts, {len(F)} tris", flush=True)
    for k in ("normal", "pierced"):
        print("APEX", k, np.round(apexes[k], 4).tolist(), flush=True)

    # --- UVs: the exact array that was baked (no re-unwrapping) -----------
    uvz = np.load(os.path.join(args.maps_dir, manifest["uv"]["uv_file"]))
    uv = uvz["uv"].astype(np.float32)
    if not np.array_equal(uvz["tris"].astype(np.int64), F.astype(np.int64)):
        raise SystemExit("uv npz triangle order does not match the upright BSNN scan mesh")
    if len(uv) != 3 * len(F):
        raise SystemExit(f"uv npz loops {len(uv)} != 3 * tris {3 * len(F)}")
    if not np.array_equal(uvz["loop_vertex_index"].astype(np.int64), F.ravel().astype(np.int64)):
        raise SystemExit("uv npz loop vertex order does not match the upright BSNN scan mesh")

    # masks are only needed for the (unchanged) pass-99 hair system
    if not args.no_hair:
        vn = chest.vertex_normals(P, F)
        curv = chest.curvatures(P, F)
        masks = chest.scan_masks(P, apexes)
        masks["crease"] = np.clip((-curv - 0.02) / 0.12, 0.0, 1.0).astype(np.float32)
        masks["ridge"] = np.clip((curv - 0.03) / 0.12, 0.0, 1.0).astype(np.float32)
        obj = chest.make_mesh(P, F, masks)
    else:
        obj = chest.make_mesh(P, F, {})
    me = obj.data

    uvl = me.uv_layers.new(name="UVMap")
    uvl.data.foreach_set("uv", uv.ravel())
    loop_vid = np.empty(len(me.loops), dtype=np.int32)
    me.loops.foreach_get("vertex_index", loop_vid)
    if not np.array_equal(loop_vid, F.ravel().astype(np.int32)):
        raise SystemExit("mesh loop order does not match the baked UV array")
    print("UV_LOADED", manifest["uv"]["uv_file"], "islands", manifest["uv"].get("islands"),
          "coverage", manifest["uv"].get("uv_area_sum"), flush=True)

    mat, audit = build_baked_material(obj, args.maps_dir, manifest, args)
    print("MATERIAL_AUDIT " + json.dumps(audit, sort_keys=True), flush=True)

    if not args.no_hair:
        chest.add_hair(obj, P, F, vn, masks, args.seed, args.hair_scale)

    # --- same world / lights / camera as scan_chest_scene.py ---------------
    chest.build_world_and_lights(Path(args.hdri))
    cam = chest.build_camera(args.view, apexes, args)

    # --- same render settings as scan_chest_scene.py -----------------------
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
    sc.render.filepath = args.out
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)

    eye = [float(v) for v in cam.location]
    target = list(chest.VIEWS[args.view].get("target", ()))
    print("RENDER_START", args.out, args.resx, args.resy, args.samples,
          "view=" + args.view, "lens=" + str(chest.VIEWS[args.view]["lens"]),
          "fstop=" + str(chest.VIEWS[args.view]["fstop"]),
          "ao_strength=" + str(args.ao_strength), "hair=" + str(not args.no_hair), flush=True)
    bpy.ops.render.render(write_still=True)

    summary = {
        "mesh": args.scan, "out": args.out, "view": args.view,
        "res": [args.resx, args.resy], "samples": args.samples,
        "eye": eye, "lens": chest.VIEWS[args.view]["lens"],
        "fstop": chest.VIEWS[args.view]["fstop"],
        "dof": (not args.no_dof), "hair": (not args.no_hair),
        "seed": args.seed, "exposure": args.exposure,
        "device": "CPU", "maps_dir": args.maps_dir, "manifest": manifest_path,
        "ao_strength": args.ao_strength,
        "sss_weight": [args.sss_weight_min, args.sss_weight_max],
        "sss_radius_scale": [args.sss_radius_min, args.sss_radius_max],
        "normal_strength": args.normal_strength,
        "coat_base": args.coat_base, "coat_wet": args.coat_wet,
        "coat_roughness": args.coat_roughness,
        "material_audit": audit,
        "seconds": round(time.time() - t0, 2),
    }
    print("BAKED_SCENE_SUMMARY " + json.dumps(summary), flush=True)
    if args.summary_json:
        with open(args.summary_json, "w") as f:
            json.dump(summary, f, indent=2)
            f.write("\n")
        print("SUMMARY_JSON", args.summary_json, flush=True)
    print("RENDER_DONE", args.out, round(time.time() - t0, 2), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
