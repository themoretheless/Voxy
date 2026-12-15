#!/usr/bin/env python3
"""Compare two completed Street world-ray audits including inputs and raw captures."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import statistics
import struct


STAGES = {
    "scene-before-taa", "taa-current", "taa-previous", "motion", "expected-depth",
    "temporal-bloom", "display-before-downsample", "final-output", "actual-gi",
    "actual-ssr", "actual-world-guide", "actual-normal-guide",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def delta(a, b, fmt):
    """Count changed bit patterns, including signed zero. Accept no tolerance."""
    size = struct.calcsize(fmt)
    require(len(a) == len(b) and len(a) % size == 0, "incompatible channels")
    changed = 0
    peak = 0.
    if a != b:
        for start in range(0, len(a), 1024):
            if a[start:start+1024] == b[start:start+1024]:
                continue
            for off in range(start, min(start+1024, len(a)), size):
                if a[off:off+size] != b[off:off+size]:
                    changed += 1
                    diff = abs(struct.unpack_from(fmt, a, off)[0] - struct.unpack_from(fmt, b, off)[0])
                    require(math.isfinite(diff), "nonfinite channel delta")
                    peak = max(peak, diff)
    return dict(channels=len(a)//size, changed=changed, max_abs=peak)


def raw(folder, stage):
    native = stage.get("source_bits_preserved_exactly", False)
    name = stage["stage"]
    require(name in STAGES and stage["raw_saved"] and stage["nonfinite_channels"] == 0,
            f"{folder}: invalid {name}")
    require(native or (stage.get("finite_source_channels_preserved_exactly")
                       and stage.get("textureLoad_only")), f"lossy capture {name}")
    if native:
        fmt, channels = {"Rgba16Float": ("<e", 4), "Rg16Float": ("<e", 2),
                         "Rgba32Float": ("<f", 4), "R32Float": ("<f", 1)}[stage["source_format"]]
        path = folder / (name + ".native.bin")
    else:
        fmt, channels = "<f", 4
        path = folder / (name + ".rgba32.bin")
    expected = math.prod(stage["size"]) * channels * struct.calcsize(fmt)
    require(expected == stage["bytes"] == path.stat().st_size, f"truncated {path}")
    return path.read_bytes(), fmt


def frame(a, b, index):
    folders = [base / "stages" / f"frame-{index:04d}" for base in (a, b)]
    meta = [json.loads((folder / "stages.json").read_bytes()) for folder in folders]
    for item in meta:
        require(not item["rendered_inputs_modified"] and not item["frame_performance_qualified"],
                "unexpected instrumentation")
        require(item["source_query_encodes_before_capture"] == index-1, "missing world frame")
    probes = [m["irradiance_probe_coefficients"] for m in meta]
    data = [(f / "probe-sh.native.bin").read_bytes() for f in folders]
    for p, buf in zip(probes, data):
        require(p["source_bits_preserved_exactly"] and p["raw_saved"]
                and not p["source_buffer_usage_modified"] and p["bytes"] == len(buf) > 0,
                "incomplete probe coefficients")
    result = dict(index=index, probes=delta(*data, "<f"),
                  probe_blake3=[p["blake3"] for p in probes], stages={})
    result["metadata_diff"] = [k for k in sorted(set(meta[0]) | set(meta[1]))
                               if k != "stages" and meta[0].get(k) != meta[1].get(k)]
    sets = [{s["stage"]: s for s in m["stages"]} for m in meta]
    for group, item in zip(sets, meta):
        require(set(group) == STAGES and len(item["stages"]) == len(STAGES),
                "missing or duplicate HDR stage")
    for name in sorted(STAGES):
        stages = [g[name] for g in sets]
        (x, fmt), (y, other) = (raw(f, s) for f, s in zip(folders, stages))
        require(fmt == other and stages[0]["size"] == stages[1]["size"], "format drift")
        require((x == y) == (stages[0]["blake3"] == stages[1]["blake3"]),
                f"hash comparison disagrees with raw data for {name}")
        result["stages"][name] = dict(delta(x, y, fmt), bytes=len(x),
                                     blake3=[s["blake3"] for s in stages],
                                     same_metadata=stages[0] == stages[1])
    uniforms = ["scene-camera-uniform", "temporal-uniform", *meta[0]["lighting_material_uniforms"]]
    require(len(uniforms) > 2, "missing material data")
    for name in uniforms:
        require(Path(name).name == name, "invalid uniform filename")
    payloads = [[(f / (name + ".bin")).read_bytes() for name in sorted(uniforms)] for f in folders]
    result["uniforms"] = len(uniforms)
    result["uniform_bytes_equal"] = payloads[0] == payloads[1]
    result["uniforms_sha256"] = [sha256(b"".join(p)).hexdigest() for p in payloads]
    result["identical"] = (not result["metadata_diff"] and result["uniform_bytes_equal"]
                           and result["probes"]["changed"] == 0
                           and all(s["same_metadata"] and s["changed"] == 0
                                   for s in result["stages"].values()))
    return result


def compare(a, b):
    audits = [json.loads((base / "audit.json").read_bytes()) for base in (a, b)]
    count = audits[0]["frames"]
    for audit in audits:
        require(audit["frames"] == count >= 4 and audit["world_query_encoded_frames"] == count-1
                and audit["world_frame_enabled"] and not audit["source_simplified"]
                and audit["gpu_samples_drained"], "incomplete or simplified capture")
        require(audit["internal_resolution"] == audit["output_resolution"] == [1920, 1080],
                "1080p required")
        times = audit["completed_render_ms"]
        require(len(times) == count and all(t > 0 and math.isfinite(t) for t in times), "bad timings")
    same_state = all(audits[0][k] == audits[1][k] for k in [
        "simulation_steps", "rendered_state_blake3", "replay_state_schema", "simulation_clock",
        "world_regions", "full_collision_triangles", "water_render_stats"])
    frames = [frame(a, b, index) for index in range(1, count+1)]
    medians = [statistics.median(r["completed_render_ms"][1:]) for r in audits]
    return dict(audits=audits, frames=frames, same_replay=same_state,
                identical=same_state and all(f["identical"] for f in frames),
                query_frame_median_ms=medians, fps_qualified=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    report = compare(args.baseline, args.candidate)
    args.out.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    for f in report["frames"]:
        print(f["index"], f["identical"], f["probes"]["changed"],
              {k: s["changed"] for k, s in f["stages"].items() if s["changed"]})
    return 0 if report["identical"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
