#!/usr/bin/env python3
"""Diagnostic emission preview: pass-103 thinness map applied on the VSNN mesh.

Renders the UV-mapped scalar as a flat emission colour from the pass-99 close
camera (500×750, 8 spp, Standard view transform), so the thin/thick structure
can be read against the anatomy.  Diagnostic only — not a look-dev render.

  BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
  $BLENDER --background --factory-startup --python tools/photoreal-anatomy/preview_scan_thickness.py -- \
      --map assets/anatomy/we-are-beautiful/derived/extras/vsn_865997_thinness_2048.png \
      --out /private/tmp/voxy-photoreal/renders/scan_vulva_pass103_thinness_applied_raw.png
"""
from __future__ import annotations

import argparse
import importlib.util
import os
import sys
from types import SimpleNamespace

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"
DEFAULT_UV = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived", "vsn_865997_uv.npz")


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec); sys.modules[name] = mod; spec.loader.exec_module(mod)
    return mod


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--mesh", default=DEFAULT_MESH)
    ap.add_argument("--uv", default=DEFAULT_UV)
    ap.add_argument("--map", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--resx", type=int, default=600)
    ap.add_argument("--resy", type=int, default=900)
    ap.add_argument("--samples", type=int, default=8)
    args = ap.parse_args(argv)

    sp = load_module("scan_pelvis_scene", os.path.join(HERE, "scan_pelvis_scene.py"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.unit_settings.system = "METRIC"
    _, pos, nrm, tris, _ = sp.load_scan(args.mesh)
    obj = sp.build_mesh(pos, nrm, tris)
    me = obj.data

    z = np.load(args.uv)
    uv = z["uv"].astype(np.float32)
    uvl = me.uv_layers.new(name="UVMap")
    uvl.data.foreach_set("uv", uv.ravel())
    loop_vid = np.empty(len(me.loops), dtype=np.int32); me.loops.foreach_get("vertex_index", loop_vid)
    assert np.array_equal(loop_vid, z["loop_vertex_index"].astype(np.int32))

    mat = bpy.data.materials.new("ThicknessPreviewEmission")
    mat.use_nodes = True
    nt = mat.node_tree; nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    em = nt.nodes.new("ShaderNodeEmission")
    tex = nt.nodes.new("ShaderNodeTexImage")
    img = bpy.data.images.load(os.path.abspath(args.map), check_existing=True)
    img.colorspace_settings.name = "Non-Color"
    tex.image = img; tex.interpolation = "Linear"; tex.extension = "EXTEND"
    uvn = nt.nodes.new("ShaderNodeUVMap"); uvn.uv_map = "UVMap"
    nt.links.new(uvn.outputs["UV"], tex.inputs["Vector"])
    nt.links.new(tex.outputs["Color"], em.inputs["Color"])
    em.inputs["Strength"].default_value = 1.0
    nt.links.new(em.outputs["Emission"], out.inputs["Surface"])
    obj.data.materials.append(mat)

    stage_args = SimpleNamespace(hdri=os.path.join(ROOT, "assets", "hdr", "studio_small_03_1k.hdr"),
                                 env_strength=0.0, env_rot=120.0, light="front", no_backdrop=True)
    sp.setup_stage(sc, stage_args)
    cam_args = SimpleNamespace(view="close", eye=None, target=None, lens=None, fstop=None,
                               no_dof=False, focus=None)
    sp.setup_camera(sc, cam_args)
    rnd = SimpleNamespace(gpu=False, samples=args.samples, seed=9917, exposure=0.0,
                          resx=args.resx, resy=args.resy, out=args.out)
    sp.setup_render(sc, rnd)
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.render.film_transparent = False
    sc.cycles.use_denoising = False
    sc.render.image_settings.color_depth = "8"
    bpy.ops.render.render(write_still=True)
    print("PREVIEW_DONE", args.out, flush=True)


if __name__ == "__main__":
    main()
