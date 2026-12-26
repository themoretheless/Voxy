#!/usr/bin/env python3
"""Run the ten adapter-dependent regressions even on a Linux software Vulkan driver."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
TESTS = (
    "fibre_scatter_preserves_draw_streams_and_neighbouring_geometry",
    "fibre_director_scatter_tracks_pose_and_preserves_neighbours",
    "inherited_colors_follow_current_sources_without_touching_geometry",
    "gpu_material_transfer_preserves_geometry_and_rejected_light",
    "resident_normal_lighting_updates_and_rejects_invalid_normals",
    "full_density_gpu_fibres_preserve_rotated_local_frames",
    "sphere_path_scale_additivity_and_opaque_occlusion",
    "wgpu_gravity_matches_the_cpu_oracle_through_the_shared_contract",
    "wgpu_pose_eval_matches_the_cpu_reference_for_a_crowd",
    "wgpu_medium_transport_matches_the_cpu_reference",
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    command = ["cargo", "test", "--locked", "--color", "never", "--no-fail-fast",
               *(["--release"] if args.release else []), *(["--offline"] if args.offline else []),
               "-p", "voxy_gpu", "-p", "voxy_render", "--lib",
               "--test", "fiber_surface", "--test", "fluid_optics", "--test", "medium_reference",
               "--test", "gravity_reference", "--test", "pose_eval_reference",
               "--", "--include-ignored", "--test-threads=1", "--format", "pretty", *TESTS]
    result = subprocess.run(command, cwd=ROOT, env=dict(os.environ, WGPU_BACKEND="vulkan"),
                            stdout=subprocess.PIPE, text=True, errors="replace")
    print(result.stdout, end="")
    if result.returncode:
        return result.returncode
    # Cargo succeeds even if no test matched a filter after a rename.
    passed = [path.split("::")[-1] for path in
              re.findall(r"^test (\S+) \.\.\. ok$", result.stdout, re.MULTILINE)]
    if sorted(passed) != sorted(TESTS):
        print(f"Expected one pass per Vulkan regression, got {passed}", file=sys.stderr)
        return 1
    print(f"Vulkan adapter checks passed: {len(passed)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
