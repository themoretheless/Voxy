#!/usr/bin/env python3
"""Pass 100 (breast) boards: A/B (pass 99 procedural vs pass 100 baked), 100% crop,
map sheet, UV layout, metrics.

Runs with the bundled Python (Pillow + numpy):

  PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
  $PY tools/photoreal-anatomy/make_breast_pbr_board.py

Inputs (defaults):
  /private/tmp/voxy-photoreal/renders/scan_breast_pass99_macro.png
  /private/tmp/voxy-photoreal/renders/scan_breast_pass100_baked_macro.png
  [optional wide]  scan_breast_pass99_wide.png / scan_breast_pass100_baked_wide.png
  assets/anatomy/we-are-beautiful/derived/bsn_865997_manifest.json (+ maps, uv npz)

Outputs (into --out-dir, default /private/tmp/voxy-photoreal/renders):
  scan_breast_pass100_baked_ab_board.png    - macro A/B side by side, metrics in footer
  scan_breast_pass100_baked_crop100.png     - 100% crop A | B | |A-B| x4
  scan_breast_pass100_baked_wide_ab_board.png (only if the wide pair exists)
  scan_breast_pass100_baked_maps.png        - 6-map contact sheet (tile size 512)
  scan_breast_pass100_baked_uv_layout.png   - UV wireframe (2048)
  scan_breast_pass100_baked_metrics.json
"""
from __future__ import annotations

import argparse
import json
import os

import numpy as np
from PIL import Image, ImageDraw

from make_scan_pbr_board import compare_metrics, font, load_rgb

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RENDERS = "/private/tmp/voxy-photoreal/renders"
DERIVED = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")


def make_ab_board(a_q, b_q, metrics, out, title, subtitle, label_a, label_b, res=2048, height=1260):
    a = Image.fromarray(a_q); b = Image.fromarray(b_q)
    wa = round(a.width * height / a.height); wb = round(b.width * height / b.height)
    a = a.resize((wa, height), Image.LANCZOS); b = b.resize((wb, height), Image.LANCZOS)
    pad = 30; gap = 26; head = 108; cap = 62; foot = 58
    W = pad * 2 + wa + gap + wb; H = pad + head + cap + height + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); d = ImageDraw.Draw(sh)
    d.text((pad, 24), title, fill=(240, 240, 240), font=font(33, True))
    d.text((pad + 0, 66), subtitle, fill=(165, 170, 178), font=font(20))
    d.text((pad, pad + head - 14), label_a, fill=(225, 225, 228), font=font(24, True))
    d.text((pad + wa + gap, pad + head - 14), label_b, fill=(225, 225, 228), font=font(24, True))
    y0 = pad + head + cap
    sh.paste(a, (pad, y0)); sh.paste(b, (pad + wa + gap, y0))
    d.rectangle([pad - 1, y0 - 1, pad + wa, y0 + height], outline=(50, 52, 58))
    d.rectangle([pad + wa + gap - 1, y0 - 1, pad + wa + gap + wb, y0 + height], outline=(50, 52, 58))
    m = metrics
    line1 = (f"mean |Δ| {m['mae_0_255']:.2f}/255 · RMSE {m['rmse_0_255']:.2f} · PSNR {m['psnr_db']:.2f} dB · "
             f"SSIM(luma) {m['ssim_luma']:.4f} · luma corr {m['luma_corr']:.4f}")
    line2 = (f"luma p50: A {m['stats_a']['luma_p50']:.3f} → B {m['stats_b']['luma_p50']:.3f}   "
             f"p10/p90: A {m['stats_a']['luma_p10']:.3f}/{m['stats_a']['luma_p90']:.3f} → "
             f"B {m['stats_b']['luma_p10']:.3f}/{m['stats_b']['luma_p90']:.3f}   "
             f"|Δluma| p50 {m['luma_abs_diff_p50']:.4f}, p95 {m['luma_abs_diff_p95']:.4f}")
    d.text((pad, y0 + height + 12), line1, fill=(230, 230, 232), font=font(22))
    d.text((pad, y0 + height + 36), line2, fill=(160, 166, 174), font=font(20))
    sh.save(out, optimize=True)
    print("BOARD", out, sh.size, os.path.getsize(out))


def make_crop_board(a_q, b_q, out, crop):
    x0, y0, x1, y1 = crop
    ac = a_q[y0:y1, x0:x1]; bc = b_q[y0:y1, x0:x1]
    diff = np.clip(np.abs(bc.astype(np.float32) - ac.astype(np.float32)).mean(axis=2) / 255.0 * 4.0, 0, 1)
    dc = np.repeat((diff * 255).astype(np.uint8)[..., None], 3, axis=2)
    ims = [Image.fromarray(ac), Image.fromarray(bc), Image.fromarray(dc)]
    w, h = ims[0].size
    pad = 26; gap = 18; head = 76; cap = 46; foot = 34
    W = pad * 2 + w * 3 + gap * 2; H = pad + head + cap + h + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 20), "PASS 100 (breast) baked — 100% crop (1:1 pixels)  ·  A procedural | B baked | |A−B|×4 (black = identical)",
            fill=(240, 240, 240), font=font(30, True))
    dr.text((pad, 54), f"BSNN 865997 macro · crop x={x0}..{x1}, y={y0}..{y1} of the 1200×1500 frame",
            fill=(160, 166, 174), font=font(19))
    labels = ["A · pass 99 procedural (100% crop)",
              "B · pass 100 baked PBR/SSS (100% crop)",
              "|A − B| ×4  (amplified difference)"]
    for i, im in enumerate(ims):
        xx = pad + i * (w + gap); yy = pad + head + cap
        dr.text((xx, pad + head - 4), labels[i], fill=(225, 225, 228), font=font(22, True))
        sh.paste(im, (xx, yy))
        dr.rectangle([xx - 1, yy - 1, xx + w, yy + h], outline=(50, 52, 58))
    acm = float(np.abs(bc.astype(np.float64) - ac.astype(np.float64)).mean())
    dr.text((pad, H - pad - 20), f"crop mean |Δ| = {acm:.2f}/255  ·  difference panel is |A−B|×4, clipped",
            fill=(160, 166, 174), font=font(19))
    sh.save(out, optimize=True)
    print("CROP_BOARD", out, sh.size, os.path.getsize(out))


def make_map_sheet(man, maps_dir, out, tile=512):
    order = ["albedo", "roughness", "normal", "ao", "sss_mask", "wet"]
    byname = {m["name"]: m for m in man["maps"]}
    pad = 22; gap = 12; head = 74; cap = 52; foot = 30
    W = pad * 2 + tile * 3 + gap * 2
    H = pad + head + (tile + cap) * 2 + gap + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 16), f"PASS 100 (breast) baked map set — BSNN 865997 · UV {man['settings']['res']}² · 6 UV-mapped PNGs",
            fill=(240, 240, 240), font=font(28, True))
    uv = man["uv"]; st = man["settings"]
    dr.text((pad, 50),
            f"Smart UV Project {st['uv_angle_deg']:.0f}° + pack_islands CONCAVE · {uv['islands']} islands · "
            f"coverage {uv['raster_coverage_fraction']*100:.1f}% · 0 zero-area UV tris · "
            f"{uv['texel_density_px_per_mm']['p50']:.2f} px/mm (median) · seam edges {uv['seam_edges']}",
            fill=(160, 166, 174), font=font(19))
    caps = {
        "albedo": ("albedo · sRGB · 8-bit RGB",
                   "baked Base Color: skin mottling/blush/veins + areola/nipple + glands"),
        "roughness": ("roughness · Non-Color · 8-bit grey",
                      "BSDF Roughness: 0.43 skin / 0.36 areola / 0.32 nipple + noise"),
        "normal": (f"normal T (+Y up) · Non-Color · {byname['normal']['bit_depth']}-bit RGB",
                   "tangent normal: pass-99 chest bump chain baked; 9 texels clamped flat"),
        "ao": (f"ao · Non-Color · {byname['ao']['bit_depth']}-bit grey",
               "scan BVH AO: 48 rays / 22 mm, 1 = open (new; pass 99 had no AO)"),
        "sss_mask": ("sss_mask · Non-Color · 8-bit grey",
                     "areola/nipple mask → SSS weight 0.125..0.285, scale 1.0"),
        "wet": ("wet · Non-Color · 8-bit grey",
                "areola/nipple coat mask → coat weight 0.030..0.160; coat rough 0.30"),
    }
    for i, nm in enumerate(order):
        m = byname[nm]
        p = os.path.join(maps_dir, m["file"])
        im = Image.open(p)
        if im.mode == "I;16":
            a = (np.asarray(im).astype(np.float32) / 65535.0 * 255.0).astype(np.uint8)
            im = Image.fromarray(a).convert("RGB")
        elif im.mode == "L":
            im = im.convert("RGB")
        else:
            im = im.convert("RGB")
        im = im.resize((tile, tile), Image.LANCZOS)
        xx = pad + (i % 3) * (tile + gap); yy = pad + head + (i // 3) * (tile + cap + gap)
        sh.paste(im, (xx, yy))
        dr.rectangle([xx - 1, yy - 1, xx + tile, yy + tile], outline=(48, 50, 56))
        line1, line2 = caps[nm]
        dr.text((xx, yy + tile + 6), line1, fill=(235, 235, 238), font=font(17, True))
        dr.text((xx, yy + tile + 26), line2, fill=(160, 166, 174), font=font(15))
    dr.text((pad, H - pad - 18),
            f"maps: assets/anatomy/we-are-beautiful/derived/bsn_865997_<map>_{man['settings']['res']}.png · "
            f"manifest: bsn_865997_manifest.json · UV: bsn_865997_uv.npz · sha256 in manifest",
            fill=(140, 146, 154), font=font(17))
    sh.save(out, optimize=True)
    print("MAP_SHEET", out, sh.size, os.path.getsize(out))


def make_uv_layout(uv_npz, res, out):
    z = np.load(uv_npz)
    uv = z["uv"].astype(np.float64).reshape(-1, 3, 2)
    im = Image.new("RGB", (res, res), (12, 14, 18)); dr = ImageDraw.Draw(im)
    for t in uv:
        pts = [(float(t[k, 0] * (res - 1)), float((1.0 - t[k, 1]) * (res - 1))) for k in range(3)]
        dr.polygon(pts, outline=(90, 150, 215))
    dr.text((14, 10), f"UV layout — BSNN 865997 breast · {len(uv)} tris, {res}² · Smart UV Project + pack_islands; "
                      f"cyan = UV edges; black = empty atlas", fill=(230, 230, 235), font=font(19))
    im.save(out, optimize=True)
    print("UV_LAYOUT", out, os.path.getsize(out))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--procedural", default=os.path.join(RENDERS, "scan_breast_pass99_macro.png"))
    ap.add_argument("--baked", default=os.path.join(RENDERS, "scan_breast_pass100_baked_macro.png"))
    ap.add_argument("--procedural-wide", default=os.path.join(RENDERS, "scan_breast_pass99_wide.png"))
    ap.add_argument("--baked-wide", default=os.path.join(RENDERS, "scan_breast_pass100_baked_wide.png"))
    ap.add_argument("--maps-dir", default=DERIVED)
    ap.add_argument("--prefix", default="bsn_865997")
    ap.add_argument("--out-dir", default=RENDERS)
    ap.add_argument("--crop", type=int, nargs=4, default=[300, 430, 900, 1090])
    args = ap.parse_args()
    os.makedirs(args.out_dir, exist_ok=True)
    a_q = load_rgb(args.procedural); b_q = load_rgb(args.baked)
    assert a_q.shape == b_q.shape, (a_q.shape, b_q.shape)
    man = json.load(open(os.path.join(args.maps_dir, f"{args.prefix}_manifest.json")))
    res = int(man["settings"]["res"])
    metrics = compare_metrics(a_q, b_q)
    metrics["procedural"] = args.procedural
    metrics["baked"] = args.baked

    normal_map_spec = next(m for m in man["maps"] if m["name"] == "normal")
    out = {"variant": "BSNN 865997 breast (pass 100 baked PBR/SSS)",
           "procedural": args.procedural, "baked": args.baked,
           "macro": metrics,
           "map_set": {"res": res, "maps": len(man["maps"]),
                       "uv_islands": man["uv"].get("islands"),
                       "uv_coverage": man["uv"]["raster_coverage_fraction"],
                       "uv_texels": man["uv"]["raster_coverage_texels"],
                       "uv_zero_area": man["uv"]["uv_zero_area_count"],
                       "texel_density_px_per_mm_mean": man["uv"]["texel_density_px_per_mm"]["mean"],
                       "texel_density_px_per_mm_p50": man["uv"]["texel_density_px_per_mm"]["p50"],
                       "uv_seam_edges": man["uv"].get("seam_edges"),
                       "normal_repair_texels": (normal_map_spec.get("normal_repair") or {}).get("texels", 0),
                       "settings": {k: man["settings"].get(k) for k in
                                    ("res", "ao_rays", "ao_seed", "samples_emission",
                                     "samples_normal", "bake_margin_px", "uv_angle_deg",
                                     "uv_margin", "uv_pack")}}}

    if os.path.exists(args.procedural_wide) and os.path.exists(args.baked_wide):
        aw = load_rgb(args.procedural_wide); bw = load_rgb(args.baked_wide)
        assert aw.shape == bw.shape
        mw = compare_metrics(aw, bw)
        mw["procedural"] = args.procedural_wide; mw["baked"] = args.baked_wide
        out["wide"] = mw
        make_ab_board(aw, bw, mw,
                      os.path.join(args.out_dir, "scan_breast_pass100_baked_wide_ab_board.png"),
                      "PASS 99 procedural  /  PASS 100 baked PBR+SSS  —  BSNN 865997 breast wide",
                      f"same camera · lights · world · DOF · hair · 1200×1500 · 64 spp CPU · same post  |  {res}² UV map set: albedo, roughness, normal, AO, sss_mask, wet",
                      "A · pass 99 procedural — node-graph masks, 8-stage bump chain",
                      "B · pass 100 baked — UV maps, no procedural surface nodes", res=res)
    else:
        print("skip wide A/B (pair missing):", args.procedural_wide, args.baked_wide)

    mp = os.path.join(args.out_dir, "scan_breast_pass100_baked_metrics.json")
    json.dump(out, open(mp, "w"), indent=2)
    print("METRICS", mp)
    for k in ("macro", "wide"):
        if k in out:
            print(k, json.dumps({x: out[k][x] for x in
                                 ("mae_0_255", "rmse_0_255", "psnr_db", "ssim_luma", "luma_corr")}))
    print("STATS A", json.dumps(metrics["stats_a"]))
    print("STATS B", json.dumps(metrics["stats_b"]))

    make_ab_board(a_q, b_q, metrics,
                  os.path.join(args.out_dir, "scan_breast_pass100_baked_ab_board.png"),
                  "PASS 99 procedural  /  PASS 100 baked PBR+SSS  —  BSNN 865997 breast macro",
                  f"same camera · lights · world · DOF · hair · 1200×1500 · 64 spp CPU · same post  |  {res}² UV map set: albedo, roughness, normal, AO, sss_mask, wet",
                  "A · pass 99 procedural — node-graph masks, 8-stage bump chain",
                  "B · pass 100 baked — UV maps, no procedural surface nodes", res=res)
    make_crop_board(a_q, b_q, os.path.join(args.out_dir, "scan_breast_pass100_baked_crop100.png"),
                    tuple(args.crop))
    make_map_sheet(man, args.maps_dir, os.path.join(args.out_dir, "scan_breast_pass100_baked_maps.png"))
    make_uv_layout(os.path.join(args.maps_dir, man["uv"]["uv_file"]), res,
                   os.path.join(args.out_dir, "scan_breast_pass100_baked_uv_layout.png"))


if __name__ == "__main__":
    main()
