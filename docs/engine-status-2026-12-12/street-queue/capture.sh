#!/bin/sh
# Run from the workspace root. Check exact-baseline workers explicitly.
set -eu
bin=${1:?street_walk executable required}
out=${2:?new capture directory required}
mkdir "$out"
export VOXY_STREET_WORLD_RAY_EXACT_WORKERS=128
export VOXY_STREET_WORLD_RAY_EXACT_GROUP=1
export VOXY_STREET_WORLD_RAY_SINGLE_CLAIM=0
env VOXY_STREET_WORLD_RAY_FRAME=1 \
    VOXY_STREET_COMPUTE_GI=1 \
    VOXY_STREET_COMPUTE_SSR=1 \
    VOXY_STREET_PAIRED_DDA=1 \
    VOXY_STREET_AA=temporal \
    VOXY_STREET_RENDER_SCALE=1 \
    VOXY_STREET_FAST_SHADING=0 \
    VOXY_STREET_WORLD_RAY_WORK_STATS=1 \
    VOXY_STREET_WORLD_RAY_BATCH_TRACE=1 \
    VOXY_STREET_WORLD_RAY_TRACE_SINGLE_REGION=1 \
    VOXY_STREET_MATERIALS="$PWD/assets/environments/original-street/materials" \
    VOXY_STREET_WORLD_RAY_INPUT_CAPTURE="$out/rays-{frame}.bin" \
    VOXY_STREET_WORLD_RAY_AUDIT_REPORT="$out/audit.json" \
    VOXY_STREET_BENCHMARK_REPORT="$out/benchmark.json" \
    VOXY_STREET_WORLD_RAY_STAGE_REPORT="$out/timing.json" \
    VOXY_STREET_WORLD_RAY_FIRST_STAGE_REPORT="$out/first-timing.json" \
    VOXY_STREET_PROBE_CACHE="$out/probes" \
    VOXY_STREET_WORLD_RAY_GPU_TIMEOUT_MS=600000 \
    VOXY_WORLD_RAY_PIPELINE_TIMING=1 \
    VOXY_STREET_BENCHMARK_PROGRESS=1 \
    VOXY_STREET_HDR_STAGE_CAPTURE="$out/stages" \
    VOXY_STREET_HDR_SOURCE_CAPTURE=1 \
    VOXY_STREET_HDR_STAGE_RAW_ALL=1 \
    "$bin" --experimental-ray-query --offscreen-benchmark --world-ray-audit-frames 4

