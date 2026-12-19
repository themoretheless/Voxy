#!/usr/bin/env python3
"""Pass 100 - Cycles look-dev for the VSNN scan using the *baked* PBR/SSS map set.

This is the baked counterpart of `scan_pelvis_scene.py --view close`.  The
camera, lights, world, DOF, render settings and post settings are identical
to pass 99 close; only the surfacing changes: instead of the procedural
Node network (noise mottling, attribute masks, bump chain) the material is
built purely from the UV-mapped maps written by `bake_scan_pbr.py`:

  albedo     -> Principled Base Color, optionally multiplied by AO
  roughness  -> Principled Roughness
  normal     -> Normal Map (tangent space, UVMap) -> Principled Normal
  ao         -> subtle cavity multiply on Base Color: lerp(1, ao, --ao-strength)
  sss_mask   -> SSS Weight = 0.15 + 0.20*mask
                Subsurface Scale = 0.85 + 0.45*mask  (radius 3.8/1.25/0.70 mm)
  wet        -> Coat Weight = 0.035 + 0.22*sss_mask + 0.38*wet
                Coat Roughness = 0.29 - 0.10*sss_mask - 0.11*wet

No procedural scan-derived masks, no Attribute nodes, no noise/Voronoi/bump
nodes are evaluated in the surface path - the shader node tree is asserted to
contain image textures + arithmetic only.  UVs are loaded from
`vsn_865997_uv.npz` (the exact UV array used for baking), not re-unwrapped.

Usage (from the repo root; raw 16-bit PNG output, post-process separately):

  BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
  $BLENDER --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_baked_scene.py -- \
      --out /private/tmp/voxy-photoreal/renders/scan_vulva_pass100_baked_close_raw.png \
      --view close --resx 1200 --resy 1800 --samples 64

Then post-process exactly like pass 99 close (see photoreal-pass-100-baked-pbr.md).
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import sys
import time

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"
DEFAULT_MAPS = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_OUT = "/private/tmp/voxy-photoreal/renders/scan_vulva_pass100_baked_close_raw.png"
PREFIX = "vsn_865997"

# Maps that must exist in the manifest for the baked material.
REQUIRED_MAPS = ("albedo", "roughness", "normal", "ao", "sss_mask", "wet")


def load_scan_module():
    path = os.path.join(HERE, "scan_pelvis_scene.py")
    spec = importlib.util.spec_from_file_location("scan_pelvis_scene", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["scan_pelvis_scene"] = mod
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
        description="Baked PBR/SSS Cycles look-dev for the VSNN vulva scan (pass 100)")
    # geometry / maps
    ap.add_argument("--mesh", default=DEFAULT_MESH)
    ap.add_argument("--maps-dir", default=DEFAULT_MAPS)
    ap.add_argument("--prefix", default=PREFIX)
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--no-hash-check", action="store_true",
                    help="skip sha256 verification of the map files against the manifest")
    # same camera/render surface as scan_pelvis_scene.py
    ap.add_argument("--view", choices=["close", "oblique", "wide"], default="close")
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
    ap.add_argument("--focus", type=float, nargs=3, default=None)
    ap.add_argument("--light", choices=["front", "soft"], default="front")
    ap.add_argument("--env-strength", type=float, default=0.075)
    ap.add_argument("--env-rot", type=float, default=120.0)
    ap.add_argument("--gpu", action="store_true", help="use Metal GPU (default: Cycles CPU)")
    ap.add_argument("--no-backdrop", action="store_true")
    ap.add_argument("--hdri", default=os.environ.get(
        "VOXY_PHOTOREAL_HDRI", os.path.join(ROOT, "assets", "hdr", "studio_small_03_1k.hdr")))
    # baked-material parameters (defaults reproduce the pass-99 values)
    ap.add_argument("--ao-strength", type=float, default=0.15,
                    help="cavity multiply of Base Color: lerp(1, ao, strength); 0 = off")
    ap.add_argument("--sss-weight-min", type=float, default=0.15)
    ap.add_argument("--sss-weight-max", type=float, default=0.35)
    ap.add_argument("--sss-radius-min", type=float, default=0.85,
                    help="Subsurface Scale at sss_mask=0")
    ap.add_argument("--sss-radius-max", type=float, default=1.30,
                    help="Subsurface Scale at sss_mask=1")
    ap.add_argument("--normal-strength", type=float, default=1.0)
    ap.add_argument("--coat-sss", type=float, default=0.22)
    ap.add_argument("--coat-wet", type=float, default=0.38)
    ap.add_argument("--coat-base", type=float, default=0.035)
    return ap.parse_args(argv)


# --------------------------------------------------------------------------
# Baked material (image textures only; no procedural scan masks)
# --------------------------------------------------------------------------
ALLOWED_NODE_TYPES = {
    "OUTPUT_MATERIAL", "BSDF_PRINCIPLED", "TEX_IMAGE", "UVMAP", "MIX_RGB",
    "MATH", "NORMAL_MAP", "SEPARATE_COLOR", "COMBINE_COLOR",
}
FORBIDDEN_NODE_TYPES = {
    "ATTRIBUTE", "TEX_NOISE", "TEX_VORONOI", "TEX_COORD", "TEX_WAVE",
    "TEX_GRADIENT", "TEX_MUSGRAVE", "TEX_MAGIC", "TEX_BRICK", "TEX_CHECKER",
    "VALTORGB", "BUMP",
}


def build_baked_material(obj, maps_dir: str, manifest: dict, args):
    """Build the fully texture-driven Principled material and audit its node tree."""
    nts = {}
    for m in manifest["maps"]:
        nts[m["name"]] = m

    mat = bpy.data.materials.new("ScanVulvaBakedPBR")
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
        # 16-bit grayscale PNGs come in as single-channel; keep 8-bit normal RGB.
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

    # --- SSS weight + radius scale driven by the baked mask ---------------
    w = math("MULTIPLY", sss, args.sss_weight_max - args.sss_weight_min, (300, 250))
    w = math("ADD", w.outputs[0], args.sss_weight_min, (450, 250), clamp=True)
    links.new(w.outputs[0], bsdf.inputs["Subsurface Weight"])
    rs = math("MULTIPLY", sss, args.sss_radius_max - args.sss_radius_min, (300, 100))
    rs = math("ADD", rs.outputs[0], args.sss_radius_min, (450, 100), clamp=True)
    links.new(rs.outputs[0], bsdf.inputs["Subsurface Scale"])
    bsdf.inputs["Subsurface Radius"].default_value = (0.0038, 0.00125, 0.00070)

    # --- wet coat: 0.035 + 0.22*sss_mask + 0.38*wet ----------------------
    cw = math("MULTIPLY", sss, args.coat_sss, (300, -80))
    cw = math("ADD", cw.outputs[0], args.coat_base, (450, -80))
    ww = math("MULTIPLY", wet, args.coat_wet, (300, -210))
    cw = math("ADD", cw.outputs[0], ww.outputs[0], (600, -130), clamp=True)
    links.new(cw.outputs[0], bsdf.inputs["Coat Weight"])
    cr = math("MULTIPLY", sss, -0.10, (300, -360))
    cr = math("ADD", cr.outputs[0], 0.29, (450, -360))
    cw2 = math("MULTIPLY", wet, -0.11, (300, -490))
    cr = math("ADD", cr.outputs[0], cw2.outputs[0], (600, -420), clamp=True)
    links.new(cr.outputs[0], bsdf.inputs["Coat Roughness"])
    bsdf.inputs["Coat IOR"].default_value = 1.33

    # --- fixed Principled constants from pass 99 --------------------------
    bsdf.inputs["IOR"].default_value = 1.42
    bsdf.inputs["Specular IOR Level"].default_value = 0.45
    bsdf.inputs["Sheen Weight"].default_value = 0.11
    bsdf.inputs["Sheen Roughness"].default_value = 0.46
    bsdf.inputs["Sheen Tint"].default_value = (1.0, 0.85, 0.72, 1.0)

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
    if not os.path.exists(args.mesh):
        raise SystemExit(f"missing scan mesh: {args.mesh}")
    manifest_path = os.path.join(args.maps_dir, f"{args.prefix}_manifest.json")
    if not os.path.exists(manifest_path):
        raise SystemExit(f"missing bake manifest: {manifest_path} (run bake_scan_pbr.py first)")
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

    sp = load_scan_module()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0

    data, pos, nrm, tris, flipped = sp.load_scan(args.mesh)
    print(f"SCAN {args.mesh}: {len(pos)} verts, {len(tris)} tris, flipped_normals={flipped}", flush=True)
    # Same outward winding/normals as pass 99 close (--shade outward).
    obj = sp.build_mesh(pos, nrm, tris)
    me = obj.data

    # --- UVs: the exact array that was baked (no re-unwrapping) -----------
    uvz = np.load(os.path.join(args.maps_dir, manifest["uv"]["uv_file"]))
    uv = uvz["uv"].astype(np.float32)
    if not np.array_equal(uvz["tris"].astype(np.int64), tris.astype(np.int64)):
        raise SystemExit("uv npz triangle order does not match the scanned mesh")
    if len(uv) != len(me.loops):
        raise SystemExit(f"uv npz loops {len(uv)} != mesh loops {len(me.loops)}")
    loop_vid = np.empty(len(me.loops), dtype=np.int32)
    me.loops.foreach_get("vertex_index", loop_vid)
    if not np.array_equal(uvz["loop_vertex_index"].astype(np.int64), loop_vid.astype(np.int64)):
        raise SystemExit("uv npz loop vertex order does not match the mesh")
    uvl = me.uv_layers.new(name="UVMap")
    uvl.data.foreach_set("uv", uv.ravel())
    print("UV_LOADED", manifest["uv"]["uv_file"], "islands", manifest["uv"].get("islands"),
          "coverage", manifest["uv"].get("uv_area_sum"), flush=True)

    mat, audit = build_baked_material(obj, args.maps_dir, manifest, args)
    print("MATERIAL_AUDIT " + json.dumps(audit, sort_keys=True), flush=True)

    # --- same stage / camera / render as scan_pelvis_scene.py --view close ---
    sp.setup_stage(sc, args)
    cam, eye, target, lens, fstop = sp.setup_camera(sc, args)
    sp.setup_render(sc, args)
    print("RENDER_START", args.out, args.resx, args.resy, args.samples,
          "view=" + args.view, "lens=" + str(lens), "fstop=" + str(fstop),
          "ao_strength=" + str(args.ao_strength), flush=True)
    bpy.ops.render.render(write_still=True)
    print("RENDER_DONE", args.out, round(time.time() - t0, 2), flush=True)
    print("BAKED_SCENE_SUMMARY " + json.dumps({
        "mesh": args.mesh, "out": args.out, "view": args.view,
        "res": [args.resx, args.resy], "samples": args.samples,
        "eye": list(eye), "target": list(target), "lens": lens, "fstop": fstop,
        "dof": (not args.no_dof), "seed": args.seed, "exposure": args.exposure,
        "light": args.light, "env_strength": args.env_strength,
        "device": "GPU" if args.gpu else "CPU",
        "maps_dir": args.maps_dir, "manifest": manifest_path,
        "ao_strength": args.ao_strength,
        "sss_weight": [args.sss_weight_min, args.sss_weight_max],
        "sss_radius_scale": [args.sss_radius_min, args.sss_radius_max],
        "normal_strength": args.normal_strength,
        "material_audit": audit,
        "seconds": round(time.time() - t0, 2),
    }), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
