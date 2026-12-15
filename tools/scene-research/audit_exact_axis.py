#!/usr/bin/env python3
"""Compare Street's exact affine transform against independent Python integers."""
import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path
import random
import struct
import subprocess

SEED = 0x564f5859
SIGN = 1 << 31
MAX = 0x7f7fffff
ONE = 0x3f800000
EDGES = (0, 1, 2, 0x7fffff, 0x800000, 0x800001, ONE-1, ONE, ONE+1, MAX-1, MAX)


def scaled(bits):
    # All finite binary32 values are represented exactly by Python's double.
    value, = struct.unpack("<f", struct.pack("<I", bits))
    if not math.isfinite(value):
        return None
    numerator, denominator = value.as_integer_ratio()
    return (numerator << 149) // denominator


def oracle(words, offset):
    values = list(map(scaled, words))
    if None in values or offset >= 512:
        return None
    t, a, x, b, y, c, z, high, low = values
    return a*x + b*y + c*z + ((t - high - low) << 149)


def cases():
    rng = random.Random(SEED)
    for i in range(9):
        for raw in [*EDGES, 0x7f800000, 0x7fc01234, 0x7f800001]:
            for sign in [0, SIGN]:
                for fill in [0, ONE]:
                    v = [fill]*9
                    v[i] = raw | sign
                    yield "edge", v, 4
    for a in EDGES:
        for b in EDGES:
            for sign in [0, SIGN]:
                yield "cancellation", [MAX,a,b|sign,a,b|(SIGN^sign),1,1,MAX,0], 498
                yield "subnormal", [1,a,b|sign,a,b|(SIGN^sign),0,0,0,1], 0
    for i in range(255):
        a = (i << 23) | rng.getrandbits(23)
        b = ((254-i) << 23) | rng.getrandbits(23)
        yield "exponent", [a,a,b,MAX,MAX,MAX,MAX,b|SIGN,1], 498
    for _ in range(2048):
        v = [rng.randrange(MAX+1) | (rng.getrandbits(1)<<31) for _ in range(9)]
        yield "random", v, rng.choice([0, 4, 498])
    yield "capacity", [ONE]*9, 512


def generate(path):
    checks = list(cases())
    with path.open("xb") as handle:
        for _, words, offset in checks:
            digits = [part for word in words for part in (word & 65535, word >> 16)]
            handle.write(struct.pack("<19I", *digits, offset).ljust(2048, b"\0"))
    return checks


def verify(checks, data):
    if len(data) != len(checks)*528:
        raise ValueError("incomplete GPU output")
    groups = Counter()
    peak = invalid = zero = 0
    for i, ((kind, words, offset), row) in enumerate(zip(checks, struct.iter_unpack("<132I", data), strict=True)):
        expected = oracle(words, offset)
        value = expected or 0
        valid, length, sign, slots, *digits = row
        reference = [(abs(value) >> (16*k)) & 65535 for k in range(128)]
        if (valid != int(expected is not None) or length != (abs(value).bit_length()+15)//16
                or sign != int(value < 0) or digits != reference
                or not offset <= slots <= min(offset+14, 512)):
            raise ValueError(f"affine mismatch {kind} {i} inputs={words} offset={offset} "
                             f"expected={expected} stored={row[:39]}")
        groups[kind] += 1
        peak = max(peak, slots-offset)
        invalid += expected is None
        zero += expected == 0
    if peak != 14 or invalid == 0 or zero == 0:
        raise ValueError("missing branch coverage")
    return dict(cases=sum(groups.values()), groups=groups, zero=zero, invalid=invalid,
                peak_temporary_slots=peak, all_digits_exact=True)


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
    env.update(VOXY_RAY_INTEGER_AUDIT="1", VOXY_RAY_INTEGER_AXIS="1",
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
