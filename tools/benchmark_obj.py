#!/usr/bin/env python3
"""Alternate two versions of the real OBJ parser in one optimized executable."""
import argparse
from collections import defaultdict
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import tempfile

from reload_timing import grid_obj

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/voxy_render/src/obj.rs"
PLAIN = """            let store: Vec<_> = words.take(5).collect();
            let values=store.as_slice();
"""


def build(temp):
    source = SOURCE.read_text()
    start = source.index("            // Four fields")
    end = source.index("            match kind {", start)
    for name, code in [("baseline", source[:start] + PLAIN + source[end:]), ("candidate", source)]:
        (temp / name).mkdir()
        (temp / f"{name}.rs").write_text(code)
        shutil.copyfile(SOURCE.with_suffix("") / "shading.rs", temp / name / "shading.rs")
    shutil.copyfile(ROOT / "tools/benchmark_obj.rs", temp / "bench.rs")
    result = subprocess.run(["cargo", "build", "--locked", "--release", "-p", "voxy_render",
                             "--message-format=json-render-diagnostics"],
                            cwd=ROOT, stdout=subprocess.PIPE, check=True)
    libs = {}
    for row in result.stdout.splitlines():
        artifact = json.loads(row)
        for path in artifact.get("filenames", []):
            if path.endswith(".rlib"):
                libs[artifact["target"]["name"]] = Path(path)
    exe = temp / ("benchmark.exe" if os.name == "nt" else "benchmark")
    subprocess.run(["rustc", "--edition=2024", "-O", "--extern", f"voxy_render={libs['voxy_render']}",
                    "--extern", f"glam={libs['glam']}", "-L", f"dependency={libs['glam'].parent}",
                    temp / "bench.rs", "-o", exe], cwd=ROOT, check=True)
    return exe


def summarize(rows):
    a, b = map(median, zip(*rows))
    p, q = [sorted(series)[math.ceil(len(series)*.99)-1] for series in zip(*rows)]
    return dict(pairs=len(rows), median_ms=[a, b], p99_ms=[p, q],
                delta_percent=round((b/a-1)*100, 2), tail_percent=round((q/p-1)*100, 2),
                wins=sum(after < before for before, after in rows))


def read_pairs(text):
    cases = defaultdict(list)
    raw = []
    for row in text.splitlines():
        name, i, a, b, n = row.split("\t")
        key = Path(name).name
        if int(i) >= 2:
            cases[key].append([1000*float(a)/int(n), 1000*float(b)/int(n)])
        raw.append("\t".join([key, i, a, b, n]))
    return {key: summarize(rows) for key, rows in cases.items()}, "\n".join(raw)+"\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", type=int, default=1, help="repetitions of one workload per timing")
    parser.add_argument("--pairs", type=int, default=220)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if not 1 <= args.batch <= 100:
        parser.error("batch must be from 1 to 100")
    if args.pairs < 5:
        parser.error("at least five pairs required")
    with tempfile.TemporaryDirectory() as folder:
        temp = Path(folder)
        grid = temp / "grid.obj"
        grid.write_bytes(grid_obj(180).encode())
        assets = ROOT / "assets/characters/blender-female"
        paths = [grid, assets / "body.obj", assets / "eye-l.obj",
                 ROOT / "examples/reference-interactive-scene/models/sculpture.obj"]
        inputs = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
        data = subprocess.check_output([build(temp), str(args.pairs), str(args.batch), *paths], text=True)
    results, raw = read_pairs(data)
    assert set(results) == set(inputs) and all(r["pairs"] == args.pairs for r in results.values())
    result = json.dumps(dict(inputs=inputs, batch=args.batch, results=results), indent=2)
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "pairs.tsv").write_text(raw)
    (args.output / "summary.json").write_text(result + "\n")
    print(result)


if __name__ == "__main__":
    main()
