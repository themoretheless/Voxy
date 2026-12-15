#!/usr/bin/env python3
"""Alternate optimized builds of the linear contact solver, checking full per-tick traces."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

from benchmark_obj import read_pairs

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/physics/src"
PATCH = ROOT / "docs/engine-status-2026-12-12/dynamics/linear-baseline.patch"
MODULES = ["linear_3d", "math", "rigid_2d", "rigid_3d", "sphere_3d", "capsule_3d", "triangle_3d"]
FLAGS = ["--edition=2024", "-C", "opt-level=3", "-C", "codegen-units=1"]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def library(folder, source, name, original):
    directory = folder / name
    directory.mkdir()
    for module in MODULES:
        shutil.copyfile(source / (module+".rs"), directory / (module+".rs"))
    shutil.copytree(source / "linear_3d", directory / "linear_3d")
    if original:
        subprocess.run(["patch", "-p0", "-i", str(PATCH)], cwd=directory, check=True)
    (directory / "lib.rs").write_text("".join(f"pub mod {m};\n" for m in MODULES))
    inputs = {str(p.relative_to(directory)): sha(p) for p in sorted(directory.rglob("*.rs"))}
    lib = folder / f"lib{name}.rlib"
    subprocess.run(["rustc", *FLAGS, "--crate-name", name, "--crate-type=rlib",
                    directory / "lib.rs", "-o", lib], check=True)
    return lib, inputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pairs", type=int, default=200)
    parser.add_argument("--scale", type=int, default=1, help="workload batches per timing")
    parser.add_argument("--baseline", type=Path, help="optional earlier physics/src tree")
    parser.add_argument("--swap", action="store_true",
                        help="exchange crate names and reverse link order, retaining A/B labels")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if not 1 <= args.scale <= 64:
        parser.error("scale must be between 1 and 64")
    if args.pairs < 5:
        parser.error("at least five pairs required")
    with tempfile.TemporaryDirectory() as temporary:
        temp = Path(temporary)
        first, second = ("after", "before") if args.swap else ("before", "after")
        old, a = library(temp, args.baseline or SOURCE, first, args.baseline is None)
        new, b = library(temp, SOURCE, second, False)
        exe = temp / "bench"
        bench = ROOT / "tools/benchmark_linear.rs"
        libs = [f"before={old}", f"after={new}"]
        if args.swap:
            libs.reverse()
        subprocess.run(["rustc", *FLAGS, "--extern", libs[0], "--extern", libs[1],
                        bench, "-o", exe], check=True)
        executable = sha(exe)
        text = subprocess.check_output([exe, str(args.pairs), str(args.scale)], cwd=temp, text=True)
        traces = {p.stem: dict(bytes=p.stat().st_size, sha256=sha(p)) for p in temp.glob("*.bin")}
    results, raw = read_pairs(text)
    assert set(results) == set(traces) == {"fall", "compound", "stack", "scatter", "bounce", "slide"}
    assert all(row["pairs"] == args.pairs for row in results.values())
    machine = platform.machine()
    if platform.system() == "Darwin":
        cpu = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], text=True, capture_output=True)
        if cpu.returncode == 0:
            machine = cpu.stdout.strip()
    summary = dict(results=results, traces=traces, before=a, after=b, bench=sha(bench),
                   flags=FLAGS, rustc=subprocess.check_output(["rustc", "-Vv"], text=True),
                   machine=machine, platform=platform.platform(), warmup_pairs=2,
                   executable=executable, swap=args.swap, scale=args.scale)
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "pairs.tsv").write_text(raw)
    (args.output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
