#!/usr/bin/env python3
"""Compare the automatic Street Nearest queue against 128 workers claiming four rays.
Warm the same irradiance cache and check every HDR stage against one frozen render.
The timed frames include diagnostic readback. They do not qualify a display.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess

import compare_street_hdr as hdr
from compare_world_queries import (ROOT, SETTINGS, check_schedule, expected_dispatch,
                                   queue_settings, scheduling, stats)


def options():
    settings = {k: v for k, v in SETTINGS.items() if "_TILE_" not in k}
    settings.update(VOXY_STREET_WORLD_RAY_GPU_TIMEOUT_MS="600000",
                    VOXY_STREET_HDR_SOURCE_CAPTURE="1", VOXY_STREET_HDR_STAGE_RAW_ALL="1")
    settings["VOXY_STREET_MATERIALS"] = str(ROOT / settings["VOXY_STREET_MATERIALS"])
    return settings


def run(binary, dest, pair, index, full_policy=False, fixed_policy=False):
    # Both builds use the automatic queue when comparing shader changes.
    policy = 1 if fixed_policy else index
    folder = dest / f"{pair}-{index}"
    folder.mkdir()
    report = folder / "audit.json"
    env = {k: v for k, v in os.environ.items() if not k.startswith(("VOXY_", "WGPU_"))}
    env.update(options(), VOXY_STREET_WORLD_RAY_AUDIT_REPORT=str(report),
               VOXY_STREET_PROBE_CACHE=str(dest / "probes"), VOXY_STREET_HDR_STAGE_CAPTURE=str(folder / "stages"))
    env.update(queue_settings(policy, full_policy))
    log = folder / "process.log"
    with log.open("xb") as handle:
        subprocess.run([binary, "--experimental-ray-query", "--offscreen-benchmark",
                        "--world-ray-audit-frames", "4"], cwd=ROOT, env=env, timeout=1800,
                       stdout=handle, stderr=subprocess.STDOUT, check=True)
    log_text = log.read_text()
    schedule = scheduling(log)
    check_schedule(schedule, policy, "full", full_policy)
    workers = expected_dispatch(policy, "full", full_policy)[0]
    hdr.require(f"exact_workers={workers} exact_group=1" in log_text, "wrong query queue")
    hdr.require('name: "Apple M4 Max"' in log_text and "backend: Metal" in log_text,
                "unqualified adapter")
    # The application keys its irradiance cache by the executable digest.
    # Each distinct build must populate its own entry before the timed pairs.
    loaded = "STREET probes=372 restored from " in log_text
    baked = "STREET probes saved to " in log_text
    hdr.require(loaded != baked, "missing or ambiguous probe cache event")
    probes = sorted(dest.glob("probes.*.vprobes"))
    hashes = {hashlib.sha256(p.read_bytes()).hexdigest() for p in probes}
    hdr.require(len(hashes) == 1, "missing or divergent probe data")
    proof = hdr.compare(dest / "0-0", folder)
    hdr.require(proof["identical"], f"changed HDR output at pair {pair} variant {index}")
    audit = proof["audits"][1]
    hdr.require(audit["frames"] == 4 and audit["world_regions"] == 40
                and audit["full_collision_triangles"] == 2523884, "incomplete scene")
    times = audit["completed_render_ms"][1:]
    return dict(pair=pair, variant=index, workers=workers, claim=schedule["nearest_queue_claim_width"],
                probes_sha256=hashes.pop(), probes_baked=baked,
                schedule=schedule, audit=hashlib.sha256(report.read_bytes()).hexdigest(), frames=times,
                state=audit["rendered_state_blake3"], identical=True, median_ms=statistics.median(times))


def freeze_probes(dest, binaries):
    """Retain both cold bakes. Isolate the timed comparison from bake variance."""
    caches = []
    for label, binary in zip(("reference", "candidate"), binaries, strict=True):
        cold = dest / label
        cold.mkdir()
        result = run(binary, cold, 0, 0, full_policy=True, fixed_policy=True)
        hdr.require(result["probes_baked"], "expected a fresh probe cache")
        cache, = cold.glob("probes.*.vprobes")
        caches.append(cache)
    report = hdr.compare(dest / "reference/0-0", dest / "candidate/0-0")
    (dest / "cold.json").write_text(json.dumps(report["frames"], indent=2, allow_nan=False) + "\n")
    # Only in the private output directory. Production caches stay keyed by
    # executable. Render the same probe coefficients in both timed arms.
    fixture = caches[0].read_bytes()
    for key in sorted({p.name for p in caches}):
        with (dest / key).open("xb") as out:
            out.write(fixture)
    return dict(cold_identical=report["identical"],
                cold_probes_sha256=[hashlib.sha256(p.read_bytes()).hexdigest() for p in caches],
                fixed_probes="reference")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--pairs", type=int, default=5)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--candidate", type=Path,
                      help="compare two builds using the same automatic full-tile policy")
    mode.add_argument("--full-policy", action="store_true",
                      help="pair 256 workers claiming one ray with the measured automatic policy")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if not 5 <= args.pairs <= 50:
        parser.error("choose 5..50 pairs")
    binary = args.binary.resolve(strict=True)
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    candidate = args.candidate.resolve(strict=True) if args.candidate else binary
    candidate_digest = hashlib.sha256(candidate.read_bytes()).hexdigest()
    dest = args.output.resolve()
    dest.mkdir(parents=True)
    samples = []
    calibration = freeze_probes(dest, (binary, candidate)) if args.candidate else {}
    with (dest / "samples.jsonl").open("x") as out:
        for pair in range(args.pairs + 1):
            for index in ([1, 0] if pair and pair % 2 == 0 else [0, 1]):
                data = run(candidate if index else binary, dest, pair, index,
                           args.full_policy or bool(args.candidate), bool(args.candidate))
                if pair == 0 and index == 0:
                    probe_digest = data["probes_sha256"]
                hdr.require(probe_digest == data["probes_sha256"], "changed irradiance probes")
                expected_bake = not args.candidate and not pair and not index
                hdr.require(data["probes_baked"] == expected_bake, "unexpected cache hit or miss")
                print(json.dumps(data, allow_nan=False), file=out, flush=True)
                print(pair, index, data["median_ms"], flush=True)
                if pair:
                    samples.append(data)
            if pair == 0:
                warm = hdr.compare(dest / "0-0", dest / "0-1")
                (dest / "warmup.json").write_text(json.dumps(warm["frames"], indent=2) + "\n")
    hdr.require(digest == hashlib.sha256(binary.read_bytes()).hexdigest(), "binary changed")
    hdr.require(candidate_digest == hashlib.sha256(candidate.read_bytes()).hexdigest(), "candidate changed")
    rows = [[s for s in samples if s["variant"] == i] for i in (0, 1)]
    summary = dict(binary=digest, probes_sha256=probe_digest, adapter="Apple M4 Max", backend="Metal",
                   pairs=args.pairs, warmup_pairs=1, settings=options(), full_policy=args.full_policy,
                   per_run=stats(*[[s["median_ms"] for s in arm] for arm in rows]),
                   frames=stats(*[[f for s in arm for f in s["frames"]] for arm in rows]),
                   identical=True, fps_qualified=False)
    if args.candidate:
        summary.update(candidate=candidate_digest, fixed_automatic_policy=True, **calibration)
    (dest / "summary.json").write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n")
    print(summary)


if __name__ == "__main__":
    main()
