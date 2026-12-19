#!/usr/bin/env python3
"""Pass 100 boards: A/B (pass 99 procedural vs pass 100 baked), 100% crop, map sheet, UV layout.

Runs with the bundled Python (Pillow + numpy):

  PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
  $PY tools/photoreal-anatomy/make_scan_pbr_board.py

Inputs (defaults):
  /private/tmp/voxy-photoreal/renders/scan_vulva_pass99_close.png
  /private/tmp/voxy-photoreal/renders/scan_vulva_pass100_baked_close.png
  assets/anatomy/we-are-beautiful/derived/vsn_865997_manifest.json (+ maps, uv npz)

Outputs (into --out-dir, default /private/tmp/voxy-photoreal/renders):
  scan_vulva_pass100_baked_ab_board.png    - A/B side by side, metrics in footer
  scan_vulva_pass100_baked_crop100.png     - 100% crop A | B | |A-B| x4
  scan_vulva_pass100_baked_maps.png        - 6-map contact sheet (tile size 512)
  scan_vulva_pass100_uv_layout.png         - UV wireframe (1024)
  scan_vulva_pass100_baked_metrics.json
"""
from __future__ import annotations

import argparse
import json
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RENDERS = "/private/tmp/voxy-photoreal/renders"
DERIVED = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
FONT_R = "/System/Library/Fonts/Supplemental/Arial.ttf"
FONT_B = "/System/Library/Fonts/Supplemental/Arial Bold.ttf"


def font(size, bold=False):
    try:
        return ImageFont.truetype(FONT_B if bold else FONT_R, size)
    except Exception:
        return ImageFont.load_default()


def luma(rgb: np.ndarray) -> np.ndarray:
    return 0.2126 * rgb[..., 0] + 0.7152 * rgb[..., 1] + 0.0722 * rgb[..., 2]


def gauss_kernel(sigma=1.5, radius=5):
    x = np.arange(-radius, radius + 1)
    k = np.exp(-(x ** 2) / (2.0 * sigma ** 2))
    return k / k.sum()


def conv_sep(img, k):
    r = len(k) // 2
    p = np.pad(img, ((0, 0), (r, r)), mode="reflect")
    tmp = sum(k[i] * p[:, i:i + img.shape[1]] for i in range(len(k)))
    p = np.pad(tmp, ((r, r), (0, 0)), mode="reflect")
    return sum(k[i] * p[i:i + img.shape[0], :] for i in range(len(k)))


def ssim(a, b):
    """Mean SSIM on luma (gaussian 11x11, sigma 1.5, standard C1/C2)."""
    k = gauss_kernel()
    mu1 = conv_sep(a, k); mu2 = conv_sep(b, k)
    s11 = conv_sep(a * a, k) - mu1 * mu1
    s22 = conv_sep(b * b, k) - mu2 * mu2
    s12 = conv_sep(a * b, k) - mu1 * mu2
    c1 = 0.01 ** 2; c2 = 0.03 ** 2
    s = ((2 * mu1 * mu2 + c1) * (2 * s12 + c2)) / ((mu1 ** 2 + mu2 ** 2 + c1) * (s11 + s22 + c2))
    return float(s.mean())


def img_stats(rgb: np.ndarray) -> dict:
    lum = luma(rgb)
    return dict(
        mean_rgb=[round(float(v), 4) for v in rgb.reshape(-1, 3).mean(0)],
        median_rgb=[round(float(v), 4) for v in np.median(rgb.reshape(-1, 3), axis=0)],
        luma_mean=round(float(lum.mean()), 4),
        luma_p10=round(float(np.percentile(lum, 10)), 4),
        luma_p50=round(float(np.percentile(lum, 50)), 4),
        luma_p90=round(float(np.percentile(lum, 90)), 4),
    )


def compare_metrics(a_q: np.ndarray, b_q: np.ndarray) -> dict:
    """a_q / b_q: uint8 HxWx3 (already after the same post)."""
    a = a_q.astype(np.float64) / 255.0
    b = b_q.astype(np.float64) / 255.0
    d = b - a
    ad = np.abs(d)
    rmse = float(np.sqrt((d ** 2).mean()) * 255.0)
    mae = float(ad.mean() * 255.0)
    psnr = float(20.0 * np.log10(255.0 / rmse)) if rmse > 0 else 99.0
    la = luma(a); lb = luma(b)
    corr = float(np.corrcoef(la.ravel(), lb.ravel())[0, 1])
    return dict(
        mae_0_255=round(mae, 4), rmse_0_255=round(rmse, 4), psnr_db=round(psnr, 3),
        ssim_luma=round(ssim(la, lb), 5), luma_corr=round(corr, 5),
        mean_signed_diff_rgb=[round(float(v), 5) for v in d.reshape(-1, 3).mean(0)],
        luma_abs_diff_p50=round(float(np.percentile(np.abs(lb - la), 50)), 5),
        luma_abs_diff_p95=round(float(np.percentile(np.abs(lb - la), 95)), 5),
        frac_pixels_abs_luma_diff_gt_0p02=round(float((np.abs(lb - la) > 0.02).mean()), 4),
        stats_a=img_stats(a), stats_b=img_stats(b),
    )


def load_rgb(path):
    return np.asarray(Image.open(path).convert("RGB"))


# --------------------------------------------------------------------------
def make_ab_board(a_q, b_q, metrics, out, res=2048, height=1350):
    a = Image.fromarray(a_q); b = Image.fromarray(b_q)
    wa = round(a.width * height / a.height); wb = round(b.width * height / b.height)
    # same aspect -> same width
    a = a.resize((wa, height), Image.LANCZOS); b = b.resize((wb, height), Image.LANCZOS)
    pad = 30; gap = 26; head = 108; cap = 62; foot = 58
    W = pad * 2 + wa + gap + wb; H = pad + head + cap + height + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); d = ImageDraw.Draw(sh)
    d.text((pad, 24), "PASS 99 procedural  /  PASS 100 baked PBR+SSS  —  VSNN 865997 close", fill=(240, 240, 240), font=font(33, True))
    d.text((pad + 0, 66),
           f"same camera · lights · world · DOF · 1200×1800 · 64 spp CPU · same post  |  {res}² UV map set: albedo, roughness, normal, AO, sss_mask, wet",
           fill=(165, 170, 178), font=font(20))
    d.text((pad, pad + head - 14), "A · pass 99 procedural — node-graph masks, 4-layer bump", fill=(225, 225, 228), font=font(24, True))
    d.text((pad + wa + gap, pad + head - 14), "B · pass 100 baked — UV maps, no procedural surface nodes", fill=(225, 225, 228), font=font(24, True))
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


def make_crop_board(a_q, b_q, out, crop=(380, 520, 980, 1420)):
    x0, y0, x1, y1 = crop
    ac = a_q[y0:y1, x0:x1]; bc = b_q[y0:y1, x0:x1]
    diff = np.clip(np.abs(bc.astype(np.float32) - ac.astype(np.float32)).mean(axis=2) / 255.0 * 4.0, 0, 1)
    dc = np.repeat((diff * 255).astype(np.uint8)[..., None], 3, axis=2)
    ims = [Image.fromarray(ac), Image.fromarray(bc), Image.fromarray(dc)]
    w, h = ims[0].size
    pad = 26; gap = 18; head = 76; cap = 46; foot = 34
    W = pad * 2 + w * 3 + gap * 2; H = pad + head + cap + h + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 20), "PASS 100 baked — 100% crop (1:1 pixels)  ·  A procedural | B baked | |A−B|×4 (black = identical)", fill=(240, 240, 240), font=font(30, True))
    dr.text((pad, 54), f"crop x={x0}..{x1}, y={y0}..{y1} of the 1200×1800 close frame", fill=(160, 166, 174), font=font(19))
    labels = ["A · pass 99 procedural (100% crop)",
              "B · pass 100 baked PBR/SSS (100% crop)",
              "|A − B| ×4  (amplified difference)"]
    for i, im in enumerate(ims):
        xx = pad + i * (w + gap); yy = pad + head + cap
        dr.text((xx, pad + head - 4), labels[i], fill=(225, 225, 228), font=font(22, True))
        sh.paste(im, (xx, yy))
        dr.rectangle([xx - 1, yy - 1, xx + w, yy + h], outline=(50, 52, 58))
    acm = float(np.abs(bc.astype(np.float64) - ac.astype(np.float64)).mean())
    dr.text((pad, H - pad - 20), f"crop mean |Δ| = {acm:.2f}/255  ·  difference panel is |A−B|×4, clipped", fill=(160, 166, 174), font=font(19))
    sh.save(out, optimize=True)
    print("CROP_BOARD", out, sh.size, os.path.getsize(out))


def make_map_sheet(man, maps_dir, out, tile=512):
    order = ["albedo", "roughness", "normal", "ao", "sss_mask", "wet"]
    byname = {m["name"]: m for m in man["maps"]}
    pad = 22; gap = 12; head = 74; cap = 52; foot = 30
    W = pad * 2 + tile * 3 + gap * 2
    H = pad + head + (tile + cap) * 2 + gap + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 16), f"PASS 100 baked map set — VSNN 865997 · UV {man['settings']['res']}² · 6 UV-mapped PNGs", fill=(240, 240, 240), font=font(28, True))
    uv = man["uv"]; st = man["settings"]
    dr.text((pad, 50), f"Smart UV Project {st['uv_angle_deg']:.0f}° · {uv['islands']} islands · coverage {uv['raster_coverage_fraction']*100:.1f}% · "
                       f"0 zero-area UV tris · {uv['texel_density_px_per_mm']['p50']:.2f} px/mm (median) · seam edges {uv['seam_edges']}",
            fill=(160, 166, 174), font=font(19))
    caps = {
        "albedo": ("albedo · sRGB · 8-bit RGB",
                   "baked Base Color network: skin/mucosa/mottling/erythema/veins"),
        "roughness": ("roughness · Non-Color · 8-bit grey",
                      "BSDF Roughness + mid/fine noise (0.135..0.53)"),
        "normal": (f"normal T (+Y up) · Non-Color · {byname['normal']['bit_depth']}-bit RGB",
                   "tangent normal: pass-99 4-layer bump chain baked"),
        "ao": (f"ao · Non-Color · {byname['ao']['bit_depth']}-bit grey",
               "scan 48-ray / 22 mm vertex AO field (1 = open)"),
        "sss_mask": ("sss_mask · Non-Color · 8-bit grey",
                     "mucosa 0..1 → SSS weight 0.15..0.35, radius ×0.85..1.30"),
        "wet": ("wet · Non-Color · 8-bit grey",
                "scan wet mask → coat weight 0.035+.22*sss+.38*wet / coat rough"),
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
            f"maps: assets/anatomy/we-are-beautiful/derived/vsn_865997_<map>_{man['settings']['res']}.png · manifest: vsn_865997_manifest.json · "
            f"UV: vsn_865997_uv.npz · sha256 in manifest", fill=(140, 146, 154), font=font(17))
    sh.save(out, optimize=True)
    print("MAP_SHEET", out, sh.size, os.path.getsize(out))


def make_uv_layout(uv_npz, res, out):
    z = np.load(uv_npz)
    uv = z["uv"].astype(np.float64).reshape(-1, 3, 2)
    im = Image.new("RGB", (res, res), (12, 14, 18)); dr = ImageDraw.Draw(im)
    for t in uv:
        pts = [(float(t[k, 0] * (res - 1)), float((1.0 - t[k, 1]) * (res - 1))) for k in range(3)]
        dr.polygon(pts, outline=(90, 150, 215))
    dr.text((14, 10), f"UV layout — {len(uv)} tris, {res}² · Smart UV Project; cyan = UV edges; black = empty atlas", fill=(230, 230, 235), font=font(19))
    im.save(out, optimize=True)
    print("UV_LAYOUT", out, os.path.getsize(out))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--procedural", default=os.path.join(RENDERS, "scan_vulva_pass99_close.png"))
    ap.add_argument("--baked", default=os.path.join(RENDERS, "scan_vulva_pass100_baked_close.png"))
    ap.add_argument("--maps-dir", default=DERIVED)
    ap.add_argument("--prefix", default="vsn_865997")
    ap.add_argument("--out-dir", default=RENDERS)
    ap.add_argument("--crop", type=int, nargs=4, default=[380, 520, 980, 1420])
    args = ap.parse_args()
    os.makedirs(args.out_dir, exist_ok=True)
    a_q = load_rgb(args.procedural); b_q = load_rgb(args.baked)
    assert a_q.shape == b_q.shape, (a_q.shape, b_q.shape)
    metrics = compare_metrics(a_q, b_q)
    metrics["procedural"] = args.procedural
    metrics["baked"] = args.baked
    mp = os.path.join(args.out_dir, "scan_vulva_pass100_baked_metrics.json")
    json.dump(metrics, open(mp, "w"), indent=2)
    print("METRICS", mp)
    print(json.dumps({k: metrics[k] for k in ("mae_0_255", "rmse_0_255", "psnr_db", "ssim_luma", "luma_corr")}, indent=1))
    print("STATS A", json.dumps(metrics["stats_a"]))
    print("STATS B", json.dumps(metrics["stats_b"]))
    man = json.load(open(os.path.join(args.maps_dir, f"{args.prefix}_manifest.json")))
    make_ab_board(a_q, b_q, metrics, os.path.join(args.out_dir, "scan_vulva_pass100_baked_ab_board.png"),
                  res=int(man["settings"]["res"]))
    make_crop_board(a_q, b_q, os.path.join(args.out_dir, "scan_vulva_pass100_baked_crop100.png"), tuple(args.crop))
    make_map_sheet(man, args.maps_dir, os.path.join(args.out_dir, "scan_vulva_pass100_baked_maps.png"))
    make_uv_layout(os.path.join(args.maps_dir, man["uv"]["uv_file"]), man["settings"]["res"],
                   os.path.join(args.out_dir, "scan_vulva_pass100_uv_layout.png"))


if __name__ == "__main__":
    main()
