#!/usr/bin/env python3
"""Pass 100: build scan-specific masks for the CC0 We Are Beautiful vulva probe.

Replaces the transferred old-patch masks (which gave pink blotches) with:
  * wet: adjacency-smoothed old wet field (x1.8, clipped 0.75) — a geometry-aligned
    mucosa prior, not a transfer of tones;
  * tones: uniform base skin colour blended to mucosa pink by wet;
  * rough: 0.46 -> 0.34 with wet;
  * patch: 0 (hair masks are not used; render with --no-hair --no-droplets).
Input:  /private/tmp/voxy-photoreal/mesh/scan_vulva_probe_from_script.json (prep_scan_probe.py output)
Output: /private/tmp/voxy-photoreal/mesh/scan_vulva_pass100_masked.json
Usage:  python3 tools/photoreal-anatomy/prep_scan_masks_v2.py [--in ...] [--out ...]
"""
import argparse, json
import numpy as np

ap = argparse.ArgumentParser()
ap.add_argument('--in', dest='inp', default='/private/tmp/voxy-photoreal/mesh/scan_vulva_probe_from_script.json')
ap.add_argument('--out', default='/private/tmp/voxy-photoreal/mesh/scan_vulva_pass100_masked.json')
a = ap.parse_args()
d = json.load(open(a.inp))
n = len(d['positions']); F = np.array(d['indices']).reshape(-1, 3)
W = np.array(d['wet'], dtype=np.float64)
for _ in range(25):
    S = np.zeros(n); C = np.zeros(n)
    for i, j in ((0, 1), (1, 2), (2, 0)):
        np.add.at(S, F[:, i], W[F[:, j]]); np.add.at(C, F[:, i], 1.0)
    W = 0.5 * W + 0.5 * S / np.maximum(C, 1.0)
W = np.clip(W * 1.8, 0.0, 0.75)
base = np.array([0.66, 0.43, 0.34]); muc = np.array([0.62, 0.29, 0.23])
d['wet'] = W.tolist()
d['tones'] = (base[None, :] * (1 - W[:, None] * 0.7) + muc[None, :] * (W[:, None] * 0.7)).tolist()
d['rough'] = np.clip(0.46 - 0.12 * W, 0.2, 0.6).tolist()
d['patch'] = [0.0] * n
json.dump(d, open(a.out, 'w'))
print('wrote', a.out, n, 'verts; wet>0.1 frac', round(float((W > 0.1).mean()), 3))
