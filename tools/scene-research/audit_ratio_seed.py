#!/usr/bin/env python3
"""Check Street's two binary32 quotient words and midpoint certificates on the GPU."""
import argparse
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import random
import struct
import subprocess

MAX = 0x7f7fffff
SIGN = 1 << 31
SEED = 0x564f5859


def power(k):
    return Fraction(1 << k) if k >= 0 else Fraction(1, 1 << -k)


def value(bits):
    """Decode exactly, including subnormals. The virtual next bin at overflow is 2**128."""
    sign = -1 if bits & SIGN else 1
    e = (bits & (SIGN - 1)) >> 23
    m = ((1 << 23) if e else 0) | (bits & 0x7fffff)
    return sign * m * power(max(e, 1) - 150)


def rounded(x):
    """Find adjacent binary32 values independently of GPU digit arithmetic."""
    left, right = 0, MAX + 1
    a = abs(x)
    while right > left + 1:
        mid = (left + right) // 2
        if value(mid) <= a:
            left = mid
        else:
            right = mid
    twice = 2*a
    boundary = value(left) + value(right)
    nearer = right if twice > boundary or (twice == boundary and left & 1) else left
    if nearer > MAX:
        return None
    return nearer | (SIGN if x < 0 else 0)


def oracle(n, d, scale):
    if not d:
        return 0, 0, 0, 0
    x = Fraction(n, d) * power(scale)
    high = rounded(x)
    if high is None:
        return 0, 0, 0, 0
    rem = x - value(high)
    low = rounded(rem)
    return high, low, 1, int(rem != value(low))


def cases():
    for n, d, k in [(0, 1, 0), (0, 0, 0), (51, 0, 8), (1, 3, 0), (1, 7, -11),
                    (1, 1, -1024), (1, 1, 128), (1, 1, 0), (1, 1, -126), (1, 1, -149),
                    ((1 << 24) - 1, 1, 104), (1, (1 << 256) - 1, 120)]:
        for sign in [1, -1]:
            yield "boundary", n * sign, d, k
    for i in [0, 1, 2, 3, 0x3fffff, 0x7ffffe, 0x7fffff, 0x800000, 0x800001,
              0x37ffffff, 0x3f7fffff, 0x3f800000, 0x3f800001, 0x3fffffff, MAX-1, MAX]:
        mid = (value(i) + value(i+1)) / 2
        for epsilon in [-1, 0, 1]:
            ratio = mid + epsilon * power(-360)
            for sign in [1, -1]:
                yield "midpoint", sign * ratio.numerator, ratio.denominator, 0
    rng = random.Random(SEED)
    for _ in range(1024):
        width = rng.choice([1, 16, 20, 31, 53, 64, 100, 149, 255, 400, 800, 1024, 1600, 1700])
        shared = 16 * rng.randint(0, min(16, (1750 - width) // 16))
        n = rng.getrandbits(width) | (1 << (width-1))
        size = max(1, min(1700, width + rng.randint(-128, 128)))
        d = rng.getrandbits(size) | (1 << (size-1))
        scale = rng.randint(-222, 130) + size - width
        yield "random", (n if rng.getrandbits(1) else -n) << shared, d << shared, scale
    # With no common factors of 2^16, building the scaled dividend for even
    # the first 24-bit quotient exceeds the original 2048-bit scratch bound.
    for i in range(1, 34, 2):
        yield "capacity", (1 << 2047) - i, (1 << 2047) + i, 0


def encode(n, d, scale, mode, seed=0):
    def digits(x):
        if x.bit_length() > 2048:
            raise ValueError("operand exceeds audit ABI")
        return [(x >> (16*i)) & 65535 for i in range(128)]
    return struct.pack("<512I", *digits(abs(n)), *digits(d), *([0]*128),
                       scale+1024, int(n < 0), mode, seed & 65535, seed >> 16, *([0]*123))


def generate(path):
    checks = []
    with path.open("xb") as output:
        for i, (kind, n, d, scale) in enumerate(cases()):
            exact = oracle(n, d, scale)
            if kind == "capacity":
                if exact[2] != 1:
                    raise ValueError("invalid capacity control")
                exact = (0, 0, 0, 0)
            for mode in (0, 1):
                output.write(encode(n, d, scale, mode))
                checks.append((i, kind, mode, exact))
            if not exact[2]:
                continue
            target = exact[0] & (SIGN - 1)
            for candidate in range(max(0, target-1), min(MAX, target+1)+1):
                output.write(encode(n, d, scale, 2, candidate))
                checks.append((i, kind, 2, (1, (target-candidate) & 0xffffffff)))
    return checks


def verify(checks, data):
    peaks = [0, 0, 0]
    groups = {}
    directions = 0
    valid = 0
    tails = 0
    for row, (idx, kind, mode, expected) in zip(struct.iter_unpack("<132I", data), checks, strict=True):
        if row[:len(expected)] != expected:
            raise ValueError(f"case {idx} ({kind}), mode {mode}: {row[:len(expected)]} != {expected}")
        peaks[mode] = max(peaks[mode], row[4])
        if mode == 1:
            groups[kind] = groups.get(kind, 0) + 1
            valid += expected[2]
            tails += expected[3]
        if mode == 2:
            directions += 1
    if not (0 < min(peaks) and max(peaks) <= 512 and tails and directions):
        raise ValueError("missing probe output")
    return dict(pairs=sum(groups.values()), groups=groups, valid=valid, nonzero_tail=tails,
                midpoint_tests=directions, peak_slots=peaks, all_bits_exact=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    folder = args.output.resolve()
    folder.mkdir(parents=True)
    src, dst = folder / "operands.bin", folder / "results.bin"
    probe = args.probe.resolve(strict=True)
    checks = generate(src)
    env = {k: v for k, v in os.environ.items() if not k.startswith(("WGPU_", "VOXY_"))}
    env.update(VOXY_RAY_INTEGER_AUDIT="1", VOXY_RAY_INTEGER_RATIO_SEED="1",
               VOXY_RAY_INTEGER_INPUT=str(src), VOXY_RAY_INTEGER_OUTPUT=str(dst))
    with (folder / "gpu.log").open("xb") as log:
        subprocess.run([probe, "--experimental"], stdout=log, stderr=subprocess.STDOUT,
                       env=env, timeout=600, check=True)
    report = verify(checks, dst.read_bytes())
    report.update(seed=SEED, sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                                     for p in [probe, src, dst]})
    (folder / "summary.json").write_text(json.dumps(report, indent=2)+"\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()

