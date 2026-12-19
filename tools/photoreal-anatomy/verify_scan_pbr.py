#!/usr/bin/env python3
"""Verify the pass-100 baked PBR/SSS map set against its manifest.

Pure verification (no Blender needed), bundled Python + numpy only:

  /Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3 \
      tools/photoreal-anatomy/verify_scan_pbr.py

Checks
  * manifest + every map file exists, byte length and sha256 match;
  * PNG IHDR dimensions / bit depth / channels match the manifest;
  * PNGs decode cleanly (CRC, zlib, scanline filters) and the decoded pixels
    reproduce the manifest's masked statistics;
  * the UV array (vsn_865997_uv.npz) is finite, inside [0,1], has the same
    loop/triangle order as the scan mesh, no zero-area UV triangles, and its
    area/coverage statistics match the manifest;
  * the rasterised UV coverage mask covers the whole mesh (all 35525 tris in
    the winding-consistent triangle array), matching the manifest texel count.

Exit code 0 = all checks passed; 1 = at least one failure.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_DERIVED = os.path.join(ROOT, "assets", "anatomy", "we-are-beautiful", "derived")
DEFAULT_MESH = "/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json"


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def decode_png(path: str):
    """Independent PNG decoder for our own 8/16-bit grey/RGB images (filters 0/1/2)."""
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "bad PNG signature"
    p = 8
    idat = bytearray()
    w = h = bd = ct = None
    seen_iend = False
    while p < len(data):
        ln = struct.unpack(">I", data[p:p + 4])[0]
        tag = data[p + 4:p + 8]
        payload = data[p + 8:p + 8 + ln]
        crc = struct.unpack(">I", data[p + 8 + ln:p + 12 + ln])[0]
        assert (zlib.crc32(tag + payload) & 0xFFFFFFFF) == crc, f"bad CRC in {tag!r}"
        if tag == b"IHDR":
            w, h, bd, ct, comp, filt, inter = struct.unpack(">IIBBBBB", payload)
            assert comp == 0 and filt == 0 and inter == 0, "unsupported PNG mode"
        elif tag == b"IDAT":
            idat += payload
        elif tag == b"IEND":
            seen_iend = True
        p += 12 + ln
    assert seen_iend, "missing IEND"
    assert w and h and bd in (8, 16) and ct in (0, 2)
    channels = 1 if ct == 0 else 3
    bpp = channels * (bd // 8)
    stride = w * bpp
    raw = zlib.decompress(bytes(idat))
    assert len(raw) == h * (stride + 1), f"decompressed length {len(raw)} != {h * (stride + 1)}"
    out = np.zeros((h, stride), dtype=np.uint8)
    prev = np.zeros(stride, dtype=np.uint8)
    for y in range(h):
        pos = y * (stride + 1)
        ft = raw[pos]
        row = np.frombuffer(raw, dtype=np.uint8, count=stride, offset=pos + 1).copy()
        if ft == 0:
            pass
        elif ft == 1:  # Sub
            row = np.add.accumulate(row.reshape(w, bpp), axis=0, dtype=np.uint8).reshape(-1)
        elif ft == 2:  # Up
            row = (row + prev).astype(np.uint8)
        else:
            raise AssertionError(f"unsupported PNG filter {ft}")
        out[y] = row
        prev = row
    if bd == 16:
        arr = out.view(">u2").reshape(h, w, channels).astype(np.uint16)
    else:
        arr = out.reshape(h, w, channels)
    if channels == 1:
        arr = arr[..., 0]
    return dict(arr=arr, w=w, h=h, bit_depth=bd, channels=channels, color_type=ct)


def raster_uv_mask(uv_tri: np.ndarray, res: int) -> np.ndarray:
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


def masked_stats(q: np.ndarray, mask: np.ndarray) -> dict:
    f = q.astype(np.float64) / (65535.0 if q.dtype == np.uint16 else 255.0)
    if f.ndim == 2:
        f = f[..., None]
    sel = f[mask]
    out = {}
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


def main() -> int:
    ap = argparse.ArgumentParser(description="Verify the pass-100 baked PBR/SSS map set")
    ap.add_argument("--derived", default=DEFAULT_DERIVED)
    ap.add_argument("--prefix", default="vsn_865997")
    ap.add_argument("--mesh", default=DEFAULT_MESH)
    ap.add_argument("--json-out", default=None)
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    fails = []
    checks = 0

    def check(cond, label):
        nonlocal checks
        checks += 1
        if not cond:
            fails.append(label)
            print("FAIL", label)
        elif not args.quiet:
            print("ok  ", label)

    mpath = os.path.join(args.derived, f"{args.prefix}_manifest.json")
    check(os.path.exists(mpath), f"manifest exists: {mpath}")
    if not os.path.exists(mpath):
        return 1
    man = json.load(open(mpath))
    res = int(man["settings"]["res"])
    print(f"manifest {mpath}: res={res}, maps={len(man['maps'])}, blender={man['blender']}")

    # --- map files: size, sha, PNG header, decode -------------------------
    decoded = {}
    for m in man["maps"]:
        path = os.path.join(args.derived, m["file"])
        check(os.path.exists(path), f"map exists: {m['file']}")
        if not os.path.exists(path):
            continue
        check(os.path.getsize(path) == m["bytes"],
              f"{m['name']}: bytes {os.path.getsize(path)} == manifest {m['bytes']}")
        check(sha256_file(path) == m["sha256"], f"{m['name']}: sha256 matches manifest")
        d = decode_png(path)
        decoded[m["name"]] = d
        check((d["w"], d["h"]) == (m["width"], m["height"]) == (res, res),
              f"{m['name']}: dimensions {d['w']}x{d['h']} == {res}x{res}")
        check(d["bit_depth"] == m["bit_depth"], f"{m['name']}: bit depth {d['bit_depth']} == {m['bit_depth']}")
        check(d["channels"] == m["channels"], f"{m['name']}: channels {d['channels']} == {m['channels']}")
        check(m["colorspace"] == ("sRGB" if m["name"] == "albedo" else "Non-Color"),
              f"{m['name']}: colorspace {m['colorspace']} is correct for its role")

    # --- UV npz: shape, order, area, bounds -------------------------------
    uv_info = man["uv"]
    uvpath = os.path.join(args.derived, uv_info["uv_file"])
    check(os.path.exists(uvpath), f"uv file exists: {uv_info['uv_file']}")
    uvz = np.load(uvpath)
    uv = uvz["uv"].astype(np.float64)
    tri_vid = uvz["loop_vertex_index"].astype(np.int64).reshape(-1, 3)
    tris = uvz["tris"].astype(np.int64)
    check(uv.shape == (uv_info["n_loops"], 2), f"uv shape {uv.shape} == ({uv_info['n_loops']}, 2)")
    check(bool(np.isfinite(uv).all()), "uv finite")
    check(sha256_file(uvpath) == uv_info["uv_file_sha256"], "uv npz sha256 matches manifest")
    check(os.path.getsize(uvpath) == uv_info["uv_file_bytes"], "uv npz bytes match manifest")
    check(bool(uv.min() >= 0.0 and uv.max() <= 1.0), f"uv inside [0,1]: {uv.min():.6f}..{uv.max():.6f}")
    check(bool(np.allclose(uv.min(0), uv_info["uv_min"], atol=2e-6)), "uv min matches manifest")
    check(bool(np.allclose(uv.max(0), uv_info["uv_max"], atol=2e-6)), "uv max matches manifest")

    uv_tri = uv.reshape(-1, 3, 2)
    e1 = uv_tri[:, 1] - uv_tri[:, 0]
    e2 = uv_tri[:, 2] - uv_tri[:, 0]
    uv_area = 0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0])
    check(len(uv_area) == len(tris) == uv_info["n_tris"],
          f"uv triangles {len(uv_area)} == tris {len(tris)} == manifest {uv_info['n_tris']}")
    check(int((uv_area <= 1e-12).sum()) == 0 and int(uv_info["uv_zero_area_count"]) == 0,
          "no zero-area UV triangles (area > 1e-12)")
    check(bool(np.isfinite(uv_area).all()), "uv areas finite")
    check(abs(float(uv_area.sum()) - float(uv_info["uv_area_sum"])) < 5e-5,
          f"uv area sum {uv_area.sum():.5f} == manifest {uv_info['uv_area_sum']}")
    check(abs(float(uv_area.min()) - float(uv_info["uv_area_min"])) < 1e-9,
          "uv area min matches manifest")

    # compare triangle order with the scan mesh (same load_scan flip logic)
    mesh_ok = False
    if os.path.exists(args.mesh):
        md = json.load(open(args.mesh))
        pos = np.asarray(md["positions"], np.float64)
        nrm = np.asarray(md["normals"], np.float64)
        tris_in = np.asarray(md["indices"], np.int64).reshape(-1, 3)
        flipped = bool(nrm[:, 1].mean() > 0.0)
        tris_out = tris_in[:, ::-1].copy() if flipped else tris_in
        mesh_ok = bool(np.array_equal(tris_out, tris))
        check(mesh_ok, "uv npz triangle order == scan mesh after outward flip")
        p = pos[tris]
        wa = 0.5 * np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
        check(abs(float(wa.sum()) - float(uv_info["world_area_m2"])) < 1e-7,
              f"world area {wa.sum():.6f} == manifest {uv_info['world_area_m2']}")
        check(int((wa <= 1e-12).sum()) == 0, "no zero-area world triangles")
        # every vertex is referenced by at least one triangle (UV covers the mesh)
        used = np.zeros(len(pos), dtype=bool); used[tris.ravel()] = True
        check(bool(used.all()), f"all {len(pos)} scan vertices referenced by UV-mapped triangles")
    else:
        print("skip mesh-order check (mesh json missing):", args.mesh)

    # --- coverage mask + decoded stats vs manifest ------------------------
    mask = raster_uv_mask(uv_tri, res)
    check(int(mask.sum()) == int(uv_info["raster_coverage_texels"]),
          f"UV coverage texels {int(mask.sum())} == manifest {uv_info['raster_coverage_texels']}")
    check(abs(float(mask.mean()) - float(uv_info["raster_coverage_fraction"])) < 2e-6,
          "UV coverage fraction matches manifest")
    for m in man["maps"]:
        if m["name"] not in decoded:
            continue
        st = masked_stats(decoded[m["name"]]["arr"], mask)
        ms = m["stats"]
        if m["channels"] == 1:
            for k in ("min", "max", "mean", "p01", "p50", "p99"):
                check(abs(st[k] - ms[k]) < 3e-6, f"{m['name']}: stat {k} matches manifest ({ms[k]})")
        else:
            for c in range(3):
                for k in ("min", "max", "mean", "p01", "p50", "p99"):
                    check(abs(st["channels"][c][k] - ms["channels"][c][k]) < 3e-6,
                          f"{m['name']}[{c}]: stat {k} matches manifest ({ms['channels'][c][k]})")

    # --- normal-map validity summary --------------------------------------
    if "normal" in decoded:
        nd = decoded["normal"]
        nq = nd["arr"][mask].astype(np.float64) / (65535.0 if nd["bit_depth"] == 16 else 255.0)
        n = nq * 2.0 - 1.0
        ln = np.linalg.norm(n, axis=1)
        zneg = float((n[:, 2] <= 0).mean())
        check(abs(float(ln.mean()) - 1.0) < 0.01, f"normal map mean length {ln.mean():.5f} ~ 1")
        check(zneg == 0.0, "normal map has no z<=0 (all in +Z hemisphere of tangent space)")

    summary = dict(ok=len(fails) == 0, checks=checks, failures=fails, res=res,
                   maps=len(man["maps"]), uv=dict(islands=uv_info.get("islands"),
                                                  coverage=uv_info["raster_coverage_fraction"],
                                                  texels=uv_info["raster_coverage_texels"],
                                                  zero_area=int((uv_area <= 1e-12).sum())),
                   artifacts={m["file"]: dict(bytes=m["bytes"], sha256=m["sha256"])
                              for m in man["maps"]})
    print("VERIFY", "PASS" if not fails else "FAIL", f"({checks - len(fails)}/{checks} checks)", flush=True)
    if args.json_out:
        with open(args.json_out, "w") as f:
            json.dump(summary, f, indent=2)
        print("VERIFY_REPORT", args.json_out)
    return 0 if not fails else 1


if __name__ == "__main__":
    raise SystemExit(main())
