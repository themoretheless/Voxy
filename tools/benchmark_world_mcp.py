#!/usr/bin/env python3
"""Metal terrain benchmark over real MCP stdio, with no window or readback of color."""
import argparse
import hashlib
import math
import json
from pathlib import Path

if __package__:
    from .test_ui_mcp import ROOT, client
else:
    from test_ui_mcp import ROOT, client


def edit_and_return(call, doc):
    for y in [10, 7]:
        doc = call("world_edit", {"expected_revision": doc["revision"], "block": "voxy:air",
                                  "min": [-3, y-2, -3], "max": [2, y, 2]})
        if doc["change"]["changedVoxels"] != 108:
            raise RuntimeError("unexpected excavation")
    doc = call("world_edit", {"expected_revision": doc["revision"], "block": "voxy:stone",
                              "min": [-1, 5, -1], "max": [-1, 5, -1]})
    original = call("world_inspect", {"fingerprint": True})
    for x in [-1, -11, -1, 0]:
        doc = call("world_travel", {"expected_revision": doc["revision"], "center": [x, 0]})
    restored = call("world_inspect", {"columns": [[-1, -1]], "fingerprint": True})
    probe = restored["columns"][0]
    if (probe["contact"] != [-1, 5, -1] or not probe["sameBlock"]
            or original["geometryLightHash"] != restored["geometryLightHash"]):
        raise RuntimeError("terrain changed after round trip")
    return doc


def run(binary, frames, warmup, overview, pipelined, edited, bodycam=False):
    with client(binary) as call:
        call("project_open", {"path": str(ROOT / "examples/empty-project/project.voxy")})
        doc = call("world_create", {"seed": 19, "radius": 8})
        if (doc["visibleChunks"], doc["residentVoxels"], doc["quads"]) != (289, 35487744, 665529):
            raise RuntimeError("unexpected terrain workload")
        if edited:
            doc = edit_and_return(call, doc)
        before = call("world_inspect", {"verify": True})
        if before["verifiedChunks"] != 289:
            raise RuntimeError("terrain rebuild incomplete")
        args = {"viewport": [1920, 1080], "frames": frames, "warmup": warmup}
        if bodycam:
            args["bodycam"] = True
        if overview:
            args["overview"] = True
        if pipelined:
            args["pipelined"] = True
        report = call("world_profile", args)
        p = report["profile"]
        if (p.get("bodycam", False) != bodycam or p["serial"] == pipelined or p["frames"] != frames or p["warmup"] != warmup or p["viewport"] != [1920, 1080]
                or p.get("overview", False) != overview or report["revision"] != doc["revision"] or p["geometryLightHash"] != before["geometryLightHash"]
                or p["backend"] != "Metal" or p["displayClock"] or p["presented"] or p["presentedFps"] is not None
                or not p["gpuComplete"] or p["timestampStatus"] != [frames + warmup, frames + warmup, 0, 0, 0]
                or p["voxelGpuMs"]["count"] != frames or p["submitAndWaitMs"]["count"] != frames):
            raise RuntimeError(f"invalid measurement {p}")
        if "offscreenFps" in p and not math.isclose(p["offscreenFps"] * p["elapsedMs"], 1000 * frames):
            raise RuntimeError("inconsistent throughput")
        report.pop("revision")
        report["verifiedChunks"] = before["verifiedChunks"]
        return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/voxy_mcp")
    parser.add_argument("--bodycam", action="store_true", help="Measure the perspective HDR scene and post-processing.")
    parser.add_argument("--pipelined", action="store_true", help="Queue two candidate frames. Baseline remains serial.")
    parser.add_argument("--edited", action="store_true", help="Excavate, build and reload four chunks before timing.")
    parser.add_argument("--overview", action="store_true")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--frames", type=int, default=3600)
    parser.add_argument("--warmup", type=int, default=120)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("at least one run required")
    bins = {"candidate": args.binary.resolve(strict=True)}
    if args.baseline:
        bins = {"baseline": args.baseline.resolve(strict=True), **bins}
    digests = {tag: hashlib.sha256(binary.read_bytes()).hexdigest() for tag, binary in bins.items()}
    expected = None
    passed = True
    with args.output.open("x", encoding="utf8") as output:
        for i in range(args.runs):
            order = list(bins) if i % 2 == 0 else list(reversed(bins))
            for tag in order:
                result = run(bins[tag], args.frames, args.warmup, args.overview,
                             args.pipelined and tag == "candidate", args.edited, args.bodycam)
                p = result["profile"]
                key = (p["geometryLightHash"], p["adapter"], p["viewport"], p["uploadBytes"])
                if expected is not None and key != expected:
                    raise RuntimeError("different workloads")
                expected = key
                cadence = p.get("completionIntervalMs", p["submitAndWaitMs"])
                if cadence["count"] != args.frames:
                    raise RuntimeError("missing completion intervals")
                ok = max(cadence["p99"], p["voxelGpuMs"]["p99"]) <= 8.33
                if tag == "candidate":
                    passed &= ok and p["offscreenFps"] >= 120
                print(json.dumps(dict(run=i+1, build=tag, sha256=digests[tag], p99Within833=ok, **result)),
                      file=output, flush=True)
                print(i+1, tag, p.get("offscreenFps"), p["voxelGpuMs"], cadence, flush=True)
    if not passed:
        raise SystemExit("resident pass misses 120 FPS or 8.33 ms p99")


if __name__ == "__main__":
    main()
