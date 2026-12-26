#!/usr/bin/env python3
"""Measure the size of editor saves against an isolated decimal-array writer.

Use two release builds from the same source. For the baseline change only
checkpoint_bytes::serialize to serializer.serialize_bytes(bytes) and omit
the then-unused Base64Display import. Both variants have the same reader.
Use --inputs pointing at a successful tools/qualify_desktop.py output.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import resource
import statistics
import subprocess
import tempfile
import time

if __package__:
    from .benchmark_checkpoints import processor
    from .qualify_desktop import GAMES, ROOT, digest, fingerprint, require
else:
    from benchmark_checkpoints import processor
    from qualify_desktop import GAMES, ROOT, digest, fingerprint, require


def run(*args):
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.perf_counter_ns()
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=600)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    out = result.stdout.decode(errors="replace")
    require(not result.returncode and "MODEL FAILED " not in out, out[-1000:])
    cpu = ((end.ru_utime - usage.ru_utime) + (end.ru_stime - usage.ru_stime)) * 1000
    return {"wall_ms": round(elapsed, 3), "process_cpu_ms": round(cpu, 3)}


def measure(args, root, name, project, slot, package, variant, pair):
    writer = getattr(args, variant)
    with tempfile.TemporaryDirectory(dir=root) as trial:
        archive = Path(trial) / "test.voxyedr"
        output = Path(trial) / "roundtrip.slot"
        write = run(writer, "--project", project, "--import-slot", slot, archive)
        size = archive.stat().st_size
        read = run(args.candidate, "--package", package, "--export-slot", archive, output)
        require(output.read_bytes() == slot.read_bytes(), f"{name} changed the checkpoint")
        print(name, variant, pair, size, "bytes", flush=True)
        return dict(variant=variant, pair=pair, archive_bytes=size, slot_sha256=digest(output),
                    write=write, read=read, load_1m=os.getloadavg()[0])


def benchmark(args):
    variants = ["baseline", "candidate"]
    hashes = {v: digest(getattr(args, v)) for v in variants}
    require(hashes["baseline"] != hashes["candidate"], "identical binaries")
    report = dict(metric="archive_bytes", cpu=processor(), os=platform.system(),
                  machine=platform.machine(), binaries=hashes, games={})
    with tempfile.TemporaryDirectory(prefix="voxy-archive-") as temporary:
        root = Path(temporary)
        for name, (example, tick, _) in GAMES.items():
            data = args.inputs / name
            package = data / "game.vpak"
            slot = data / "pause.slot"
            project = root / name
            title = json.loads((ROOT / "examples" / example / "project.voxy").read_bytes())["name"]
            run(args.candidate, "--create-project", project, title, "--template", name)
            source = fingerprint(project)
            inputs = digest(package), digest(slot)
            trials = []
            for pair in range(1, args.pairs + 1):
                for label in variants if pair % 2 else reversed(variants):
                    trials.append(measure(args, root, name, project, slot, package, label, pair))
            require((digest(package), digest(slot)) == inputs and fingerprint(project) == source,
                    "input changed during measurements")
            sizes = {v: [t["archive_bytes"] for t in trials if t["variant"] == v] for v in variants}
            wins = [100.0 * (a - b) / a for a, b in zip(sizes["baseline"], sizes["candidate"])]
            report["games"][name] = dict(tick=tick, package_sha256=inputs[0], slot_bytes=slot.stat().st_size,
                samples=trials, median_bytes={v: statistics.median(sizes[v]) for v in variants},
                median_reduction_pct=statistics.median(wins), worst_reduction_pct=min(wins))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("baseline", "candidate", "inputs", "output"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    args = parser.parse_args()
    require(args.pairs >= 5 and not args.output.exists(), "use at least five pairs and a fresh path")
    report = benchmark(args)
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2)
        stream.write("\n")
    for game in report["games"].values():
        require(game["median_reduction_pct"] >= 5 and game["worst_reduction_pct"] >= -3,
                "size gate failed")


if __name__ == "__main__":
    main()
