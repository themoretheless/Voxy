#!/usr/bin/env python3
"""Pair two release Street binaries, including the production Nearest queue.

The measure is submit-to-readback for an archived tile, not a frame time.
Each process prepares the original scene once. Keep only one GPU job in flight.
"""
import argparse
import contextlib
import hashlib
import json
import math
import os
from pathlib import Path
import select
import statistics
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[2]
DEFAULT = ROOT / "docs/engine-status-2026-12-12/street-replay"
SETTINGS = {
    "VOXY_STREET_WORLD_RAY_FRAME": "1",
    "VOXY_STREET_COMPUTE_GI": "1", "VOXY_STREET_COMPUTE_SSR": "1",
    "VOXY_STREET_PAIRED_DDA": "1", "VOXY_STREET_AA": "temporal",
    "VOXY_STREET_RENDER_SCALE": "1", "VOXY_STREET_FAST_SHADING": "0",
    "VOXY_STREET_WORLD_RAY_TILE_WIDTH": "64",
    "VOXY_STREET_WORLD_RAY_TILE_HEIGHT": "16",
    "VOXY_STREET_MATERIALS": "assets/environments/original-street/materials",
}


def receive(child, timeout=180):
    if not select.select([child.stdout], [], [], timeout)[0]:
        raise TimeoutError("no reply from Street")
    line = child.stdout.readline()
    if not line:
        raise RuntimeError(f"Street stopped during replay ({child.poll()})")
    return json.loads(line)


@contextlib.contextmanager
def replay(binary, diagnostics, settings=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith("VOXY_")}
    command = [binary.resolve(), "--experimental-ray-query", "--replay-world-input"]
    with diagnostics.open("xb") as log, subprocess.Popen(
            command, cwd=ROOT, env=env | (settings or SETTINGS), stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=log) as process:
        try:
            yield process, receive(process)
            process.stdin.write(bytes(4))
            process.stdin.flush()
            if process.wait(timeout=90) != 0:
                raise RuntimeError(f"Street failed at shutdown, see {diagnostics}")
        finally:
            if process.poll() is None:
                process.kill()


def stats(left, right):
    def distribution(values):
        return [statistics.median(values), sorted(values)[math.ceil(.99 * len(values)) - 1]]
    a, b = distribution(left), distribution(right)
    return dict(median_ms=[a[0], b[0]], p99_ms=[a[1], b[1]],
                median_percent=100 * (b[0] / a[0] - 1), p99_percent=100 * (b[1] / a[1] - 1),
                candidate_wins=sum(y < x for x, y in zip(left, right, strict=True)))


def compare(children, capture, pairs, transcript, capacity=1024):
    if not 80 <= capture.stat().st_size <= capacity * 80:
        raise ValueError(f"invalid tile size for {capture}")
    data = capture.read_bytes()
    n, tail = divmod(len(data), 80)
    if tail or not 1 <= n <= capacity:
        raise ValueError(f"incomplete tile for {capture}")
    expected = None
    times = [[], []]
    for pair in range(pairs + 1):
        for index in ([1, 0] if pair and pair % 2 == 0 else [0, 1]):
            child = children[index]
            child.stdin.write(struct.pack("<I", n) + data)
            child.stdin.flush()
            row = receive(child)
            print(json.dumps(dict(case=capture.name, pair=pair, variant=index, **row)),
                  file=transcript, flush=True)
            elapsed = row.pop("submit_readback_ms")
            if not math.isfinite(elapsed) or elapsed <= 0:
                raise ValueError("invalid timer")
            if row["rays"] != n or sum(row["states"]) != n:
                raise ValueError("wrong ray count")
            if expected is None:
                expected = row
            if expected != row:
                raise ValueError(f"input or Nearest result changed on {capture}, pair {pair}")
            if pair:
                times[index].append(elapsed)
    return dict(sha256=hashlib.sha256(data).hexdigest(), **expected, **stats(*times))


def queue_settings(index, full_policy):
    if full_policy and index:
        return {}
    workers = 256 if index or full_policy else 128
    return {"VOXY_STREET_WORLD_RAY_EXACT_WORKERS": str(workers),
            "VOXY_STREET_WORLD_RAY_EXACT_GROUP": "1",
            "VOXY_STREET_WORLD_RAY_SINGLE_CLAIM": "1" if workers == 256 else "0"}


def expected_dispatch(index, tile, full_policy):
    if full_policy and index and tile == "full":
        return 512, 1, [256, 1024], True
    workers = 256 if index or full_policy else 128
    return workers, 1 if workers == 256 else 4, [512, workers], False


def check_schedule(schedule, index, tile, full_policy):
    _, claim, workspace, seed = expected_dispatch(index, tile, full_policy)
    if not (schedule["kind"] == "Nearest" and not schedule["software_nearest"]
            and schedule["nearest_queue_claim_width"] == claim
            and schedule["primitive_group_width"] == 2
            and schedule["winner_workspace"] == workspace
            and schedule["certified_ratio_seed"] is seed
            and not schedule["source_simplified"]):
        raise ValueError(f"unexpected Street scheduling {schedule}")


def scheduling(log):
    prefix = "STREET WORLD SCHEDULING "
    schedule, = [json.loads(row[len(prefix):]) for row in log.read_text().splitlines()
                 if row.startswith(prefix)]
    return schedule


def replay_settings(tile, queue_pair, full_policy=False):
    width, height = (512, 256) if tile == "full" else (64, 16)
    common = SETTINGS | {"VOXY_STREET_WORLD_RAY_TILE_WIDTH": str(width),
                         "VOXY_STREET_WORLD_RAY_TILE_HEIGHT": str(height)}
    if not (queue_pair or full_policy):
        return [common.copy(), common.copy()], width * height
    return [common | queue_settings(i, full_policy) for i in (0, 1)], width * height


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--pairs", type=int, default=20)
    parser.add_argument("--inputs", type=Path, default=DEFAULT)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--tile", choices=["small", "full"], default="small")
    dispatch = parser.add_mutually_exclusive_group()
    dispatch.add_argument("--full-policy", action="store_true",
                          help="pair 256 workers claiming one ray with the measured automatic policy")
    dispatch.add_argument("--queue-pair", action="store_true",
                        help="pair 128 workers claiming four rays with 256 claiming one")
    args = parser.parse_args()
    settings, capacity = replay_settings(args.tile, args.queue_pair, args.full_policy)
    if not 5 <= args.pairs <= 1000:
        parser.error("--pairs must be in 5..1000")
    captures = sorted(args.inputs.glob("*.bin"))
    if not captures:
        parser.error("no tiles")
    args.output.mkdir(parents=True, exist_ok=False)
    children = []
    builds = []
    results = {}
    with contextlib.ExitStack() as stack:
        for i, binary in enumerate((args.reference, args.candidate)):
            digest = hashlib.sha256(binary.read_bytes()).hexdigest()
            child, meta = stack.enter_context(replay(binary, args.output / f"{i}.log", settings[i]))
            children.append(child)
            builds.append(dict(sha256=digest, **meta))
            if meta.get("capacity", 1024) != capacity:
                raise ValueError("unexpected tile capacity")
            if args.full_policy:
                schedule = scheduling(args.output / f"{i}.log")
                check_schedule(schedule, i, args.tile, True)
                builds[i]["scheduling"] = schedule
                workers, _, workspace, _ = expected_dispatch(i, args.tile, True)
                if meta["exact_workers"] != workers or meta["workgroup"] != 1 or meta[
                        "winner_workspace"] != workspace:
                    raise ValueError("unexpected full tile dispatch")
            if args.queue_pair and (meta["exact_workers"] != (128, 256)[i]
                                    or meta["workgroup"] != 1):
                raise ValueError("unexpected worker count or group size")
        keys = ["adapter", "backend", "trees", "seed"]
        keys.append("node_reciprocal" if args.queue_pair or args.full_policy else "exact_workers")
        if any(builds[0][key] != builds[1][key] for key in keys):
            raise ValueError("incompatible GPU, source or dispatch settings")
        with (args.output / "samples.jsonl").open("x") as transcript:
            for path in captures:
                results[path.name] = compare(children, path, args.pairs, transcript, capacity)
                print(path.name, results[path.name]["median_ms"], flush=True)
    summary = dict(builds=builds, pairs=args.pairs, warmup_pairs=1, settings=settings,
                   results=results, fps_qualified=False)
    (args.output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
