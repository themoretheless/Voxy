#!/usr/bin/env python3
"""Pass 103 boards: thickness map sheet + pass-101 vs thickness-SSS A/B + metrics.

Bundled Python (Pillow + numpy), no Blender:

  PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
  $PY tools/photoreal-anatomy/make_scan_thickness_board.py

Inputs (defaults):
  assets/anatomy/we-are-beautiful/derived/extras/vsn_865997_thickness_manifest.json
  assets/anatomy/we-are-beautiful/derived/extras/vsn_865997_{thickness,thickness_norm,thinness,height,thickness_measured}_2048.png
  docs/.../scan_vulva_pass101_baked4096_close.png  (pass-101 baseline, same post)
  /private/tmp/voxy-photoreal/renders/scan_vulva_pass103_thickness_sss_close.png
  /private/tmp/voxy-photoreal/renders/scan_vulva_pass103_thickness_sss_s2_close.png (optional diagnostic)

Outputs (into --out-dir, default /private/tmp/voxy-photoreal/renders):
  scan_vulva_pass103_thickness_maps.png     - map contact sheet (thickness false colour,
                                              thinness, curvature pseudo-height, measured mask)
  scan_vulva_pass103_thickness_ab_board.png - pass 101 baked4096 | pass 103 thickness SSS (S=1)
  scan_vulva_pass103_thickness_crop100.png  - 100 % crop: A | B | |A-B| x16
  scan_vulva_pass103_thickness_s2_board.png - pass 101 | S=1 | S=2 diagnostic (if S2 exists)
  photoreal-pass-103-thickness-metrics.json - all metrics + thickness stats
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
RENDERS = "/private/tmp/voxy-photoreal/renders"
DERIVED = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
EXTRAS = os.path.join(DERIVED, "extras")
DOCS = os.path.join(ROOT, "docs", "photoreal-anatomy-2026-12-16")
FONT_R = "/System/Library/Fonts/Supplemental/Arial.ttf"
FONT_B = "/System/Library/Fonts/Supplemental/Arial Bold.ttf"

sys.path.insert(0, HERE)
from make_scan_pbr_board import font, luma, ssim, compare_metrics, load_rgb  # noqa: E402


def sha256_file(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for ch in iter(lambda: f.read(1 << 20), b""):
            h.update(ch)
    return h.hexdigest()


# inferno-like ramp for thickness (0 mm dark -> 30 mm bright)
_STOPS = [(0.00, (8, 6, 22)), (0.22, (60, 20, 100)), (0.45, (150, 40, 110)),
          (0.66, (220, 85, 55)), (0.85, (245, 165, 45)), (1.00, (252, 240, 180))]


def colorize(t01: np.ndarray) -> np.ndarray:
    t = np.clip(t01, 0.0, 1.0)
    xs = np.array([s[0] for s in _STOPS])
    out = np.zeros(t.shape + (3,), dtype=np.float64)
    for c in range(3):
        ys = np.array([s[1][c] for s in _STOPS], dtype=np.float64)
        out[..., c] = np.interp(t, xs, ys)
    return out.astype(np.uint8)


def _thumb(im: Image.Image, tile: int) -> Image.Image:
    return im.convert("RGB").resize((tile, tile), Image.LANCZOS)


# --------------------------------------------------------------------------
def make_map_sheet(exman, extras, out, tile=512):
    m = exman
    prefix = m["source_uv"].replace("_uv.npz", "")
    res = int(m["res"])
    raw = np.asarray(Image.open(os.path.join(extras, f"{prefix}_thickness_{res}.png"))).astype(np.float64)
    t_mm = raw / 65535.0 * 100.0
    t01 = np.clip(t_mm / m["parameters"]["max_thickness_m"] / 1000.0, 0, 1)
    thick_rgb = Image.fromarray(colorize(t01))
    thin = Image.open(os.path.join(extras, f"{prefix}_thinness_{res}.png"))
    height = Image.open(os.path.join(extras, f"{prefix}_height_{res}.png"))
    meas = Image.open(os.path.join(extras, f"{prefix}_thickness_measured_{res}.png"))

    pad = 22; gap = 14; head = 86; cap = 58; foot = 46
    W = pad * 2 + tile * 2 + gap
    H = pad + head + (tile + cap) * 2 + gap + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 14), f"PASS 103 — {prefix} geometric thickness proxy · {res}² UV maps",
            fill=(240, 240, 240), font=font(24, True))
    fs = m["field_stats"]
    dr.text((pad, 50),
            f"BVH inward rays: straight −n + {fs['hemisphere_bundle']['rays_per_vertex']}-ray inward hemisphere · "
            f"30 mm cap/fallback · measured {100*(1-fs['fraction_at_fallback_cap']):.1f}% verts · "
            f"straight-ray hits {100*fs['straight_ray']['hit_fraction']:.1f}% · UV coverage {m['uv']['raster_coverage_fraction']*100:.1f}%",
            fill=(160, 166, 174), font=font(16))

    panels = [
        (thick_rgb, "thickness · 16-bit raw → false colour 0..30 mm",
         f"min(straight −n, 32-ray hemisphere min, 30 mm cap) · p50 {m['stats']['thickness_mm']['p50']:.1f} · mean {m['stats']['thickness_mm']['mean']:.1f} mm"),
        (thin, "thinness · 8-bit (1 = thin → more SSS, 0 = thick / fallback)",
         f"1 − thickness/30 mm · mean {m['stats']['thinness']['mean']:.3f} · p50 {m['stats']['thinness']['p50']:.3f} · max {m['stats']['thinness']['max']:.3f}"),
        (height, "curvature pseudo-height · 8-bit (1 = ridge, 0 = sulcus) — aux",
         "not metric height: 0.5 − curv/(2·0.10), cotan-Laplacian mean curvature"),
        (meas, "measured mask · 8-bit (1 = ray returned < 30 mm, 0 = fallback)",
         f"measured texels {m['diagnostic_maps'][0]['stats']['measured_texel_fraction']:.3f} · "
         f"fallback {100*fs['fraction_at_fallback_cap']:.1f}% of verts"),
    ]
    for i, (im, l1, l2) in enumerate(panels):
        xx = pad + (i % 2) * (tile + gap)
        yy = pad + head + (i // 2) * (tile + cap + gap)
        sh.paste(_thumb(im, tile), (xx, yy))
        dr.rectangle([xx - 1, yy - 1, xx + tile, yy + tile], outline=(50, 52, 58))
        dr.text((xx, yy + tile + 7), l1, fill=(236, 236, 238), font=font(15, True))
        dr.text((xx, yy + tile + 29), l2, fill=(160, 166, 174), font=font(14))
    dr.text((pad, H - pad - 20),
            f"derived/extras/{prefix}_<map>_{res}.png · manifest {prefix}_thickness_manifest.json · "
            f"UV = pass-100 {prefix}_uv.npz (untouched)",
            fill=(140, 146, 154), font=font(14))
    sh.save(out, optimize=True)
    print("THICKNESS_MAP_SHEET", out, sh.size, os.path.getsize(out))


# --------------------------------------------------------------------------
def make_ab_board(a_q, b_q, metrics, out, *, res=4096, title="", labels=("A", "B"), height=1350):
    a = Image.fromarray(a_q); b = Image.fromarray(b_q)
    wa = round(a.width * height / a.height); wb = round(b.width * height / b.height)
    a = a.resize((wa, height), Image.LANCZOS); b = b.resize((wb, height), Image.LANCZOS)
    pad = 30; gap = 26; head = 108; cap = 62; foot = 58
    W = pad * 2 + wa + gap + wb; H = pad + head + cap + height + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); d = ImageDraw.Draw(sh)
    d.text((pad, 24), title, fill=(240, 240, 240), font=font(31, True))
    d.text((pad, 66),
           "same camera · lights · world · DOF · 1200×1800 · 64 spp CPU · same pass-99 post | "
           f"pass-101 map set: hi4096 4096² baked PBR + thickness thinness 2048²",
           fill=(165, 170, 178), font=font(19))
    d.text((pad, pad + head - 14), labels[0], fill=(225, 225, 228), font=font(23, True))
    d.text((pad + wa + gap, pad + head - 14), labels[1], fill=(225, 225, 228), font=font(23, True))
    y0 = pad + head + cap
    sh.paste(a, (pad, y0)); sh.paste(b, (pad + wa + gap, y0))
    d.rectangle([pad - 1, y0 - 1, pad + wa, y0 + height], outline=(50, 52, 58))
    d.rectangle([pad + wa + gap - 1, y0 - 1, pad + wa + gap + wb, y0 + height], outline=(50, 52, 58))
    m = metrics
    line1 = (f"mean |Δ| {m['mae_0_255']:.2f}/255 · RMSE {m['rmse_0_255']:.2f} · PSNR {m['psnr_db']:.2f} dB · "
             f"SSIM(luma) {m['ssim_luma']:.4f} · luma corr {m['luma_corr']:.4f}")
    line2 = (f"luma mean: A {m['stats_a']['luma_mean']:.4f} → B {m['stats_b']['luma_mean']:.4f}   "
             f"|Δluma| p50 {m['luma_abs_diff_p50']:.4f}, p95 {m['luma_abs_diff_p95']:.4f}   "
             f"frac |Δluma|>0.02: {m['frac_pixels_abs_luma_diff_gt_0p02']*100:.2f}%")
    d.text((pad, y0 + height + 12), line1, fill=(230, 230, 232), font=font(22))
    d.text((pad, y0 + height + 36), line2, fill=(160, 166, 174), font=font(20))
    sh.save(out, optimize=True)
    print("AB_BOARD", out, sh.size, os.path.getsize(out))


def make_crop_board(a_q, b_q, out, crop=(360, 450, 960, 1350), amplify=16.0, title=""):
    x0, y0, x1, y1 = crop
    ac = a_q[y0:y1, x0:x1]; bc = b_q[y0:y1, x0:x1]
    diff = np.clip(np.abs(bc.astype(np.float32) - ac.astype(np.float32)).mean(axis=2) / 255.0 * amplify, 0, 1)
    dc = np.repeat((diff * 255).astype(np.uint8)[..., None], 3, axis=2)
    ims = [Image.fromarray(ac), Image.fromarray(bc), Image.fromarray(dc)]
    w, h = ims[0].size
    pad = 26; gap = 18; head = 82; cap = 48; foot = 36
    W = pad * 2 + w * 3 + gap * 2; H = pad + head + cap + h + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 20), title or "PASS 103 thickness SSS — 100% crop (1:1 pixels) · A pass101 | B pass103 S=1 | |A−B|×16",
            fill=(240, 240, 240), font=font(27, True))
    dr.text((pad, 58),
            f"crop x={x0}..{x1}, y={y0}..{y1} of the 1200×1800 close frame · difference panel |A−B|×{amplify:.0f}, clipped",
            fill=(160, 166, 174), font=font(18))
    labels = ["A · pass 101 baked 4096² (baseline)",
              "B · pass 103 baked + thickness SSS (S=1.0)",
              f"|A − B| ×{amplify:.0f}  (amplified difference)"]
    for i, im in enumerate(ims):
        xx = pad + i * (w + gap); yy = pad + head + cap
        dr.text((xx, pad + head - 4), labels[i], fill=(225, 225, 228), font=font(21, True))
        sh.paste(im, (xx, yy))
        dr.rectangle([xx - 1, yy - 1, xx + w, yy + h], outline=(50, 52, 58))
    acm = float(np.abs(bc.astype(np.float64) - ac.astype(np.float64)).mean())
    dr.text((pad, H - pad - 20), f"crop mean |Δ| = {acm:.2f}/255  ·  difference ×{amplify:.0f}, clipped",
            fill=(160, 166, 174), font=font(18))
    sh.save(out, optimize=True)
    print("CROP_BOARD", out, sh.size, os.path.getsize(out))


def make_s3_board(a_q, b_q, c_q, mab, mac, out, height=1200):
    """Optional 3-up: pass101 | S=1 | S=2 diagnostic."""
    ims = [Image.fromarray(x) for x in (a_q, b_q, c_q)]
    ws = [round(im.width * height / im.height) for im in ims]
    ims = [im.resize((w, height), Image.LANCZOS) for im, w in zip(ims, ws)]
    pad = 26; gap = 20; head = 96; cap = 54; foot = 54
    W = pad * 2 + sum(ws) + gap * 2; H = pad + head + cap + height + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 18), "PASS 103 thickness-SSS diagnostic — pass 101 baseline | S=1.0 | S=2.0 (exaggerated)",
            fill=(240, 240, 240), font=font(28, True))
    dr.text((pad, 56), "same camera / lights / maps / 64 spp / post · S = --thickness-strength; thin = more SSS",
            fill=(160, 166, 174), font=font(18))
    labels = ["A · pass101 baseline (no thickness)", "B · pass103 S=1.0", "C · pass103 S=2.0 (diagnostic)"]
    x = pad
    for i, (im, w) in enumerate(zip(ims, ws)):
        yy = pad + head + cap
        dr.text((x, pad + head - 6), labels[i], fill=(225, 225, 228), font=font(21, True))
        sh.paste(im, (x, yy)); dr.rectangle([x - 1, yy - 1, x + w, yy + height], outline=(50, 52, 58))
        x += w + gap
    dr.text((pad, H - pad - 24),
            f"S=1 vs pass101: PSNR {mab['psnr_db']:.2f} dB, SSIM {mab['ssim_luma']:.4f}, MAE {mab['mae_0_255']:.2f}/255   |   "
            f"S=2 vs pass101: PSNR {mac['psnr_db']:.2f} dB, SSIM {mac['ssim_luma']:.4f}, MAE {mac['mae_0_255']:.2f}/255",
            fill=(160, 166, 174), font=font(18))
    sh.save(out, optimize=True)
    print("S3_BOARD", out, sh.size, os.path.getsize(out))


# --------------------------------------------------------------------------
def make_applied_preview(man, renders, out):
    """Compose the two emission diagnostics (thinness / sss_mask applied on the mesh)."""
    pa = os.path.join(renders, "scan_vulva_pass103_thinness_applied_raw.png")
    pb = os.path.join(renders, "scan_vulva_pass103_sssmask_applied_raw.png")
    if not (os.path.exists(pa) and os.path.exists(pb)):
        return
    a = Image.open(pa).convert("RGB"); b = Image.open(pb).convert("RGB")
    w, h = a.size
    pad = 26; gap = 20; head = 84; cap = 46; foot = 34
    W = pad * 2 + w * 2 + gap; H = pad + head + cap + h + foot + pad
    sh = Image.new("RGB", (W, H), (16, 17, 20)); dr = ImageDraw.Draw(sh)
    dr.text((pad, 16), "PASS 103 thickness proxy applied on VSNN — emission preview, close camera (diagnostic, not look-dev)",
            fill=(240, 240, 240), font=font(24, True))
    dr.text((pad, 52), "same UV / mesh / close camera · Standard view · thinness (1 = thin → more SSS) vs existing sss_mask = mucosa",
            fill=(160, 166, 174), font=font(17))
    dr.text((pad, pad + head - 4), "A · thinness (pass-103 geometric proxy, 1 = thin / 0 = thick-cap)",
            fill=(230, 230, 232), font=font(20, True))
    dr.text((pad + w + gap, pad + head - 4), "B · sss_mask = mucosa (pass-99 heuristic mask)",
            fill=(230, 230, 232), font=font(20, True))
    y0 = pad + head + cap
    sh.paste(a, (pad, y0)); sh.paste(b, (pad + w + gap, y0))
    dr.rectangle([pad - 1, y0 - 1, pad + w, y0 + h], outline=(50, 52, 58))
    dr.rectangle([pad + w + gap - 1, y0 - 1, pad + w + gap + w, y0 + h], outline=(50, 52, 58))
    c = man["correlations"]
    dr.text((pad, H - pad - 18),
            f"thinness mean {man['stats']['thinness']['mean']:.3f} (covered texels) · "
            f"raw no-return fallback {100*man['field_stats']['fraction_at_fallback_cap']:.1f}% verts · "
            f"corr thinness↔sss_mask {c['thinness_vs_sss_mask']:+.3f}, thinness↔AO {c['thinness_vs_ao']:+.3f} (texels)",
            fill=(160, 166, 174), font=font(17))
    sh.save(out, optimize=True)
    print("APPLIED_PREVIEW", out, sh.size, os.path.getsize(out))


# --------------------------------------------------------------------------
def main():
    ap = argparse.ArgumentParser(description="Pass 103 thickness boards + metrics")
    ap.add_argument("--extras", default=EXTRAS)
    ap.add_argument("--docs", default=DOCS)
    ap.add_argument("--out-dir", default=RENDERS)
    ap.add_argument("--baseline", default=os.path.join(DOCS, "scan_vulva_pass101_baked4096_close.png"))
    ap.add_argument("--variant", default=os.path.join(RENDERS, "scan_vulva_pass103_thickness_sss_close.png"))
    ap.add_argument("--variant-s2", default=os.path.join(RENDERS, "scan_vulva_pass103_thickness_sss_s2_close.png"))
    ap.add_argument("--pass99", default=os.path.join(DOCS, "scan_vulva_pass99_close.png"))
    args = ap.parse_args()
    os.makedirs(args.out_dir, exist_ok=True)
    man = json.load(open(os.path.join(args.extras, "vsn_865997_thickness_manifest.json")))

    make_map_sheet(man, args.extras, os.path.join(args.out_dir, "scan_vulva_pass103_thickness_maps.png"))
    make_applied_preview(man, args.out_dir,
                         os.path.join(args.out_dir, "scan_vulva_pass103_thickness_applied_preview.png"))
    bsn_man_path = os.path.join(args.extras, "bsn_865997_thickness_manifest.json")
    if os.path.exists(bsn_man_path):
        make_map_sheet(json.load(open(bsn_man_path)), args.extras,
                       os.path.join(args.out_dir, "scan_breast_pass103_thickness_maps.png"))

    base = load_rgb(args.baseline)
    var = load_rgb(args.variant)
    assert base.shape == var.shape, (base.shape, var.shape)
    m1 = compare_metrics(base, var)
    m1["baseline"] = args.baseline; m1["variant"] = args.variant

    make_ab_board(base, var, m1,
                  os.path.join(args.out_dir, "scan_vulva_pass103_thickness_ab_board.png"),
                  res=4096,
                  title="PASS 101 baked 4096²  /  PASS 103 baked + thickness-SSS (S=1.0) — VSNN 865997 close",
                  labels=("A · pass 101 baked 4096² (baseline)",
                          "B · pass 103 baked + thickness SSS · S=1.0 · thinness map 2048²"))
    make_crop_board(base, var, os.path.join(args.out_dir, "scan_vulva_pass103_thickness_crop100.png"),
                    crop=(360, 450, 960, 1350), amplify=16.0,
                    title="PASS 103 thickness SSS — 100% crop (1:1 pixels) · A pass101 | B pass103 S=1 | |A−B|×16")

    out = dict(pass_=103, baseline=args.baseline, variant_s1=args.variant,
               metrics_s1_vs_pass101=m1)

    if os.path.exists(args.variant_s2):
        var2 = load_rgb(args.variant_s2)
        assert var2.shape == base.shape
        m2 = compare_metrics(base, var2)
        m2["baseline"] = args.baseline; m2["variant"] = args.variant_s2
        out["variant_s2"] = args.variant_s2
        out["metrics_s2_vs_pass101"] = m2
        make_s3_board(base, var, var2, m1, m2,
                      os.path.join(args.out_dir, "scan_vulva_pass103_thickness_s2_board.png"))
        make_crop_board(base, var2,
                        os.path.join(args.out_dir, "scan_vulva_pass103_thickness_s2_crop100.png"),
                        crop=(360, 450, 960, 1350), amplify=8.0,
                        title="PASS 103 thickness SSS S=2 diagnostic — 100% crop · A pass101 | C S=2 | |A−C|×8")

    # distance to the procedural pass-99 close (secondary, not ground truth)
    if os.path.exists(args.pass99):
        p99 = load_rgb(args.pass99)
        out["vs_pass99"] = dict(
            pass101=compare_metrics(p99, base),
            variant_s1=compare_metrics(p99, var),
        )
        if "metrics_s2_vs_pass101" in out:
            out["vs_pass99"]["variant_s2"] = compare_metrics(p99, load_rgb(args.variant_s2))

    out["thickness_map"] = dict(
        files={m["name"]: m["file"] for m in man["maps"]},
        aux={m["name"]: m["file"] for m in man.get("auxiliary_maps", [])},
        diag={m["name"]: m["file"] for m in man.get("diagnostic_maps", [])},
        stats=man["stats"], field_stats=man["field_stats"], correlations=man["correlations"],
        validation=dict(ok=man["validation"]["ok"], n_pass=man["validation"]["n_pass"],
                        n_checks=man["validation"]["n_checks"]),
        manifest_sha256=sha256_file(os.path.join(args.extras, "vsn_865997_thickness_manifest.json")),
    )
    mp = os.path.join(args.out_dir, "photoreal-pass-103-thickness-metrics.json")
    json.dump(out, open(mp, "w"), indent=1)
    print("METRICS", mp)
    print("S1 vs pass101:", json.dumps({k: m1[k] for k in
          ("mae_0_255", "rmse_0_255", "psnr_db", "ssim_luma", "luma_corr")}))
    if "metrics_s2_vs_pass101" in out:
        print("S2 vs pass101:", json.dumps({k: out["metrics_s2_vs_pass101"][k] for k in
              ("mae_0_255", "rmse_0_255", "psnr_db", "ssim_luma", "luma_corr")}))
    if "vs_pass99" in out:
        for k, v in out["vs_pass99"].items():
            print("vs pass99", k, json.dumps({q: v[q] for q in ("mae_0_255", "psnr_db", "ssim_luma")}))


if __name__ == "__main__":
    main()
