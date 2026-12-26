#!/usr/bin/env python3
"""Prepare a CC0 We Are Beautiful STL scan for the offline look-dev probe.

The scans carry positions only. This helper:
  * parses the binary STL and welds duplicate vertices by rounded position,
  * applies the per-scan rotation/scale/translation that maps the anatomy to the
    existing look-dev pelvis target `(0, -0.0605, 0.03)` (metres), and
  * optionally transfers the old procedural masks (`tones`, `wet`, `rough`,
    `patch`) from the in-repo FemaleDemo pelvis export by a smoothed k-nearest
    lookup.  The masks are only a probe: they were authored for different
    geometry and are not a substitute for scan-derived PBR/SSS maps.

Output JSON is consumed by `female_pelvis_scene.py` (same keys as
`female_pelvis.json`).  These are offline look-dev probes, not in-engine assets.

Example:
  python3 tools/photoreal-anatomy/prep_scan_probe.py --scan vulva-stand \
    --masks-from /private/tmp/voxy-photoreal/mesh/female_pelvis.json \
    --out /private/tmp/voxy-photoreal/mesh/scan_vulva_probe.json
"""
from __future__ import annotations

import argparse
import json
import pathlib
import struct

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets" / "anatomy" / "we-are-beautiful"

# Transform recipes validated visually against axis views of the raw scans.
# `rot` maps raw scan (x,y,z) to the look-dev axes (frontal view = -Y, Z up).
SCANS = {
    "vulva-stand": {
        "file": "865997-VSNN-1_surface.stl",
        "scale": 0.001,
        # after rotation, absolute vulva centre in scan units
        "vulva_abs": (-23.70, -3.95, 126.40),
        "rot": lambda x, y, z: (y, -x, z),
        "target": (0.0, -0.0605, 0.03),
    },
    "vulva-lying": {
        "file": "289574-VLNN-1_surface.stl",
        "scale": 0.001,
        "vulva_abs": (17.47, 55.16, -2.72),
        "rot": lambda x, y, z: (-x, z, y),
        "target": (0.0, -0.0605, 0.03),
        # The lying scan's more readable side is +Y in the unflipped frame;
        # --flip-180 rotates it around Z about the target so it faces -Y.
        "flip": True,
    },
}


def read_stl(path: pathlib.Path) -> tuple[np.ndarray, np.ndarray]:
    data = path.read_bytes()
    if len(data) < 84:
        raise SystemExit(f"{path}: truncated STL")
    count = struct.unpack("<I", data[80:84])[0]
    rec = np.dtype([("n", "<f4", 3), ("v", "<f4", (3, 3)), ("attr", "<u2")])
    if 84 + count * rec.itemsize != len(data):
        raise SystemExit(f"{path}: not binary STL or truncated triangles")
    tri = np.frombuffer(data, dtype=rec, count=count, offset=84)["v"].astype(np.float64).reshape(-1, 3)
    # Weld by rounded position; average duplicate positions, drop duplicate
    # triangles whose three welded indices repeat.
    _, inv = np.unique(np.round(tri, 2), axis=0, return_inverse=True)
    inv = inv.reshape(-1)
    n = int(inv.max()) + 1
    pos = np.zeros((n, 3), np.float64)
    np.add.at(pos, inv, tri)
    pos /= np.bincount(inv)[:, None]
    idx = inv.reshape(-1, 3)
    keep = (idx[:, 0] != idx[:, 1]) & (idx[:, 1] != idx[:, 2]) & (idx[:, 0] != idx[:, 2])
    idx = idx[keep]
    return pos, idx


def vertex_normals(pos: np.ndarray, idx: np.ndarray) -> np.ndarray:
    a, b, c = pos[idx[:, 0]], pos[idx[:, 1]], pos[idx[:, 2]]
    fn = np.cross(b - a, c - a)
    vn = np.zeros_like(pos)
    for k in range(3):
        np.add.at(vn, idx[:, k], fn)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
    return vn


def transfer_masks(pos: np.ndarray, ref_path: pathlib.Path, k: int = 16, sigma: float = 0.006, wet_scale: float = 0.65):
    ref = json.loads(ref_path.read_text())
    old = np.asarray(ref["positions"], np.float32)
    old_t = np.asarray(ref["tones"], np.float32)
    old_w = np.asarray(ref["wet"], np.float32)
    old_r = np.asarray(ref["rough"], np.float32)
    old_p = np.asarray(ref["patch"], np.float32)
    p = pos.astype(np.float32)
    out_t = np.zeros((len(p), 3), np.float32)
    out_w = np.zeros(len(p), np.float32)
    out_r = np.zeros(len(p), np.float32)
    out_p = np.zeros(len(p), np.float32)
    for i in range(0, len(p), 256):
        chunk = p[i : i + 256]
        d2 = ((chunk[:, None, :] - old[None, :, :]) ** 2).sum(-1)
        if len(old) < k:
            j = np.tile(np.arange(len(old)), (len(chunk), 1))
            dd = np.take_along_axis(d2, j, axis=1)
        else:
            j = np.argpartition(d2, k - 1, axis=1)[:, :k]
            dd = np.take_along_axis(d2, j, axis=1)
        w = np.exp(-dd / (2.0 * sigma * sigma))
        sw = w.sum(1, keepdims=True)
        w = np.divide(w, sw, out=np.zeros_like(w), where=sw > 0.0)
        w[np.squeeze(sw, 1) == 0.0, 0] = 1.0
        out_t[i : i + 256] = np.einsum("ij,ijk->ik", w, old_t[j])
        out_w[i : i + 256] = np.einsum("ij,ij->i", w, old_w[j])
        out_r[i : i + 256] = np.einsum("ij,ij->i", w, old_r[j])
        out_p[i : i + 256] = np.einsum("ij,ij->i", w, old_p[j])
    out_w *= wet_scale
    return out_t, out_w, out_r, out_p


def prepare(scan: str, masks_from: pathlib.Path | None, flip: bool) -> dict:
    spec = SCANS[scan]
    pos, idx = read_stl(ASSETS / spec["file"])
    x, y, z = pos[:, 0], pos[:, 1], pos[:, 2]
    rx, ry, rz = spec["rot"](x, y, z)
    p = np.stack([rx, ry, rz], axis=1) * spec["scale"]
    p += np.asarray(spec["target"]) - np.asarray(spec["vulva_abs"]) * spec["scale"]
    tx, ty, tz = spec["target"]
    if flip:
        # 180 degrees about Z through the target: x' = 2tx-x, y' = 2ty-y.
        p[:, 0] = 2.0 * tx - p[:, 0]
        p[:, 1] = 2.0 * ty - p[:, 1]
    n = vertex_normals(p, idx)
    if masks_from is not None:
        t, w, r, pa = transfer_masks(p, masks_from)
    else:
        t = np.tile(np.asarray([0.60, 0.38, 0.30], np.float32), (len(p), 1))
        w = np.zeros(len(p), np.float32)
        r = np.full(len(p), 0.55, np.float32)
        pa = np.ones(len(p), np.float32)
    print(f"{scan}: {len(p)} verts, {len(idx)} tris, bbox {p.min(0).round(3)} .. {p.max(0).round(3)}")
    return {
        "positions": p.tolist(),
        "normals": n.tolist(),
        "indices": idx.reshape(-1).tolist(),
        "tones": t.tolist(),
        "wet": w.tolist(),
        "rough": r.tolist(),
        "patch": pa.tolist(),
        "body_parameters": {},
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--scan", choices=sorted(SCANS), required=True)
    ap.add_argument("--masks-from", type=pathlib.Path, default=None)
    ap.add_argument("--flip-180", action="store_true", default=None)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    args = ap.parse_args()
    flip = SCANS[args.scan].get("flip", False) if args.flip_180 is None else args.flip_180
    payload = prepare(args.scan, args.masks_from, flip)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(payload))
    print("wrote", args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
