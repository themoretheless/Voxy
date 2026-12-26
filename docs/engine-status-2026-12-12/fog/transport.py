#!/usr/bin/env python3
"""Reproduce the single-cell fog comparison and verify every output pixel."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "crates/voxy_render/src"
FILES = ["medium_transport", "droplet_extinction_common", "droplet_extinction_scene",
         "scene_fog/optics", "scene_fog_output"]
CASES = ["river", "inside", "axial", "grid", "unlit"]
STRESS = CASES + ["one", "odd", "limit", "dense", "thin", "empty", "near", "many"]


def original(directory, *, interior_only=False):
    """Reverse just the shader optimization in an isolated copy."""
    subprocess.run(["patch", "-s", "-p4", "-i", str(HERE / "interior-baseline.patch")],
                   cwd=directory, check=True)
    if interior_only:
        return
    subprocess.run(["patch", "-s", "-p4", "-i", str(HERE / "transport-baseline.patch")],
                   cwd=directory, check=True)


def build(out):
    target = out / "target"
    command = ["cargo", "build", "--locked", "--offline", "--release", "-j2",
               "--target-dir", target, "-p", "voxy_render", "--lib", "--example", "droplet_extinction_smoke",
               "--message-format=json-render-diagnostics"]
    libs = {}
    for line in subprocess.check_output(command, cwd=ROOT).splitlines():
        item = json.loads(line)
        if item["reason"] == "compiler-artifact":
            for path in item["filenames"]:
                if path.endswith(".rlib"):
                    libs[item["target"]["name"]] = path
    command = ["rustc", "--edition", "2024", "-O", "-L", f"dependency={target}/release/deps"]
    for name in ["wgpu", "glam", "pollster", "bytemuck", "blake3"]:
        command.extend(["--extern", f"{name}={libs[name]}"])
    binary = out / "transport"
    subprocess.run(command + [HERE / "transport.rs", "-o", binary], cwd=ROOT, check=True)
    return binary


def run(binary, out, before, after, name, pairs, frames, precision, *options):
    with (out / name).open("xb") as output:
        subprocess.run([binary, before, after, str(pairs), str(frames), precision, *options],
                       cwd=out, stdout=output, stderr=subprocess.STDOUT, check=True)


def parse(log, cases, pairs, frames):
    lines = log.read_text().splitlines()
    data = {k: {"A": [], "B": []} for k in cases}
    hashes = {}
    index = 1
    for case in cases:
        for i in range(1, pairs + 1):
            for arm in ("01" if i % 2 else "10"):
                row = lines[index].split(" ", 4)
                index += 1
                if row[:3] != [case, str(i), arm] or len(row[3]) != 64:
                    raise ValueError(f"Unexpected row {index} in {log}")
                if hashes.setdefault(case, row[3]) != row[3]:
                    raise ValueError(f"Changed image in {case}")
                samples = json.loads(row[4])
                if len(samples) != frames or not all(
                        type(x) in (int, float) and 0 < x and math.isfinite(x) for x in samples):
                    raise ValueError(f"Invalid GPU samples for {case}")
                data[case]["AB"[int(arm)]].append(samples)
    if index != len(lines):
        raise ValueError(f"Unexpected trailing output in {log}")
    return lines[0], data, hashes


def p99(row):
    return sorted(row)[math.ceil(0.99 * len(row)) - 1]


def stats(rows):
    return dict(p50_ms=statistics.median(statistics.median(row) for row in rows),
                p99_ms=statistics.median(p99(row) for row in rows),
                pooled_p99_ms=p99(sum(rows, [])),
                runs=[[len(row), min(row), statistics.median(row), p99(row), max(row)]
                      for row in rows])


def verify_sweep(log):
    """Verify 128 sample counts × 12 lighting setups, with two frames per arm."""
    rows = log.read_text().splitlines()
    if len(rows) != 1 + 128 * 12 * 2:
        raise ValueError("incomplete sweep")
    hashes = []
    for i in range(1, len(rows), 2):
        pair = [row.split(" ", 4) for row in rows[i:i + 2]]
        for arm, row in enumerate(pair):
            if row[:3] != ["sweep", "1", str(arm)] or len(row[3]) != 64:
                raise ValueError(f"invalid sweep row at {i + arm}")
            timings = json.loads(row[4])
            if len(timings) != 2 or not all(math.isfinite(v) and v > 0 for v in timings):
                raise ValueError(f"invalid sweep timings at {i + arm}")
        if pair[0][3] != pair[1][3]:
            raise ValueError(f"sweep mismatch at pair {i // 2}")
        hashes.append(bytes.fromhex(pair[0][3]))
    return dict(adapter=rows[0], cases=len(hashes), pixels=len(hashes) * 128 * 72,
                hashes_sha256=hashlib.sha256(b"".join(hashes)).hexdigest())


def summarize(out, *, interior_only=False):
    metadata = json.loads((out / "inputs.json").read_text())
    pairs, frames = (24, 256) if interior_only else (5, 192)
    adapter, data, hashes = parse(out / "rgba16.log", CASES, pairs, frames)
    other, _, stress = parse(out / "rgba32.log", STRESS, 1, 2)
    if adapter != other or not any(x in adapter for x in ("IntegratedGpu", "DiscreteGpu")):
        raise ValueError("Both runs require the same hardware adapter")
    report = dict(metadata, adapter=adapter, stress_rgba32_blake3=stress, cases={},
                  order=["AB" if i % 2 == 0 else "BA" for i in range(pairs)], warmup=5,
                  run_columns=["frames", "min_ms", "p50_ms", "p99_ms", "max_ms"])
    for case, runs in data.items():
        a, b = stats(runs["A"]), stats(runs["B"])
        delta = {k: (b[k] / a[k] - 1) * 100 for k in ("p50_ms", "p99_ms", "pooled_p99_ms")}
        report["cases"][case] = dict(baseline=a, candidate=b,
                                     delta_percent=delta, rgba16_blake3=hashes[case])
    if interior_only:
        report["sweep"] = verify_sweep(out / "sweep.log")
        if report["sweep"]["adapter"] != adapter:
            raise ValueError("sweep used another device")
    losses = [name for name in CASES[1:]
              if report["cases"][name]["delta_percent"]["p99_ms"] > 3]
    gain = report["cases"]["river"]["delta_percent"]["p50_ms"]
    report.update(control_losses=losses, accepted=gain <= -5 and not losses)
    return report


def fingerprint(directory):
    return {key: hashlib.sha256((directory / (key + ".wgsl")).read_bytes()).hexdigest()
            for key in FILES}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, help="previously compiled transport.rs")
    parser.add_argument("--summary-only", action="store_true")
    parser.add_argument("--interior", action="store_true", help="isolate the interior-ray optimization and sweep")
    args = parser.parse_args()
    out = args.output.resolve()
    if not args.summary_only:
        out.mkdir()
        binary = args.binary.resolve(strict=True) if args.binary else build(out)
        before = out / "before"
        after = out / "after"
        after.mkdir()
        for name in FILES:
            path = after / (name + ".wgsl")
            path.parent.mkdir(exist_ok=True)
            shutil.copyfile(SOURCE / (name + ".wgsl"), path)
        shutil.copytree(after, before)
        original(before, interior_only=args.interior)
        metadata = dict(before=fingerprint(before), after=fingerprint(after),
                        load=os.getloadavg(), binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest())
        (out / "inputs.json").write_text(json.dumps(metadata))
        run(binary, out, before, after, "rgba32.log", 1, 2, "rgba32")
        pairs, frames = (24, 256) if args.interior else (5, 192)
        run(binary, out, before, after, "rgba16.log", pairs, frames, "rgba16")
        if args.interior:
            run(binary, out, before, after, "sweep.log", 1, 2, "rgba32", "--sweep")
    report = summarize(out, interior_only=args.interior)
    print(json.dumps(report, indent=2))
    return 0 if report["accepted"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
