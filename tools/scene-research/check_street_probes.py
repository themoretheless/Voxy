#!/usr/bin/env python3
"""Rebake Original Street lighting and compare all 48 raw HDR captures across processes."""
import argparse
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import compare_street_hdr as hdr
from compare_street_queue import run


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compare(reference, folder):
    report = hdr.compare(reference / "0-0", folder / "0-0")
    samples = [next(p.glob("probes.*.vprobes")).read_bytes() for p in (reference, folder)]
    hdr.require(all(len(b) == 64 + 372 * 64 + 4 for b in samples), "wrong probe count")
    changed = [i for i in range(372)
               if samples[0][64+i*64:128+i*64] != samples[1][64+i*64:128+i*64]]
    stages = [{stage: info["changed"] for stage, info in frame["stages"].items()
               if info["changed"]} for frame in report["frames"]]
    hdr.require(len(stages) == 4, "missing audit frames")
    return dict(identical=report["identical"] and samples[0] == samples[1],
                same_replay=report["same_replay"], changed_probes=changed, changed_stages=stages)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.runs < 2:
        parser.error("at least two independent bakes required")
    binary = args.binary.resolve(strict=True)
    output = args.output.resolve()
    output.mkdir(parents=True)
    reference = output / "reference"
    reference.mkdir()
    builds = digest(binary)
    runs = []
    result = dict(executable_sha256=builds, runs=runs, repeats=args.runs,
                  completed=False, identical=False, fps_qualified=False)

    def capture(folder):
        hdr.require(digest(binary) == builds, "binary changed during measurement")
        audit = run(binary, folder, 0, 0, full_policy=True, fixed_policy=True)
        hdr.require(audit["probes_baked"], "unexpected probe cache hit")
        runs.append(dict(bake=audit, **compare(reference, folder)))
        print(len(runs), audit["probes_sha256"], runs[-1]["changed_probes"],
              runs[-1]["changed_stages"], flush=True)

    def save():
        (output / "summary.json").write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")

    try:
        capture(reference)
        save()
        for _ in range(1, args.runs):
            # Keep peak storage bounded to the first and current capture.
            with TemporaryDirectory(dir=output) as folder:
                capture(Path(folder))
            save()
        hdr.require(digest(binary) == builds, "binary changed during measurement")
        result.update(completed=True, identical=all(r["identical"] for r in runs))
    finally:
        save()
    return 0 if result["identical"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
